use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent},
    execute,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
    terminal,
};
use rand::RngExt;
use std::{
    collections::VecDeque,
    io::{Write, stdout},
    time::Duration,
};

// i16 because deltas can be -1 (left, up).
type Direction = (i16, i16);

const RIGHT: Direction = (1, 0);
const LEFT: Direction = (-1, 0);
const UP: Direction = (0, -1); // y increased downward, so "up" = -1
const DOWN: Direction = (0, 1);

#[derive(PartialEq)]
enum Mode {
    Auto,
    Manual,
}

struct Food {
    x: u16,
    y: u16,
    symbol: char,
}

impl Food {
    fn new(width: u16, height: u16) -> Self {
        // Generate a random number and store it in `rng`
        let mut rng = rand::rng();
        Self {
            x: rng.random_range(0..width),
            // saturating_sub(1): reserve bottom row for status bar.
            // Also guards against height==0 underflowing to 65535.
            y: rng.random_range(0..height.saturating_sub(1)),
            symbol: if rng.random_bool(0.5) { '❄' } else { '📦' },
        }
    }

    fn respawn(&mut self, width: u16, height: u16) {
        let mut rng = rand::rng();
        self.x = rng.random_range(0..width);
        self.y = rng.random_range(0..height.saturating_sub(1));
        self.symbol = if rng.random_bool(0.5) { '❄' } else { '📦' };
    }
}

struct Snake {
    // body[0] = head. body[last] = tail tip.
    // VecDeque because snake movement = push_front (new head) + pob_back (drop tail)
    body: VecDeque<(u16, u16)>,
    dir: Direction,
}

impl Snake {
    fn new() -> Self {
        let mut body = VecDeque::new();
        body.push_back((10, 10)); // head
        body.push_back((9, 10)); // body
        body.push_back((8, 10)); // tail
        Self { body, dir: RIGHT }
    }

    fn reset(&mut self) {
        self.body.clear();
        self.body.push_back((10, 10));
        self.body.push_back((9, 10));
        self.body.push_back((8, 10));
        self.dir = RIGHT;
    }

    fn update(&mut self, width: u16, height: u16) {
        let (hx, hy) = *self.body.front().expect("snake has no body");
        let nx = (i32::from(hx) + i32::from(self.dir.0)).rem_euclid(i32::from(width));
        let ny = (i32::from(hy) + i32::from(self.dir.1)).rem_euclid(i32::from(height));
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        self.body.push_front((nx as u16, ny as u16));
        // Pop the tail — this is what makes the snake "move" without growing.
        // When we eat food we'll skip this pop, which grows the snake by 1.
        self.body.pop_back();
    }

    const fn set_direction(&mut self, new_dir: Direction) {
        // Block 180° reversal: opposite directions sum to (0,0).
        // RIGHT + LEFT = (1,0)+(-1,0) = (0,0) → blocked
        // RIGHT + DOWN = (1,0)+(0,1) = (1,1) → allowed
        if (self.dir.0 + new_dir.0 != 0) || (self.dir.1 | new_dir.1 != 0) {
            self.dir = new_dir;
        }
    }

    fn check_self_collision(&self) -> bool {
        let (hx, hy) = *self.body.front().expect("snake has no body");
        // Does any segement after the head share the head's position?
        self.body.iter().skip(1).any(|&(x, y)| x == hx && y == hy)
    }

    fn autopilot(&mut self, food_x: u16, food_y: u16) {
        let (hx, hy) = *self.body.front().expect("snake has no body");
        // Greedy: move toward food along whichever axis is misaligned.
        if hx < food_x && self.dir != LEFT {
            self.set_direction(RIGHT);
        } else if hx > food_x && self.dir != RIGHT {
            self.set_direction(LEFT);
        } else if hy < food_y && self.dir != UP {
            self.set_direction(DOWN);
        } else if hy > food_y && self.dir != DOWN {
            self.set_direction(UP);
        }
    }
}

fn setup_terminal() -> std::io::Result<()> {
    terminal::enable_raw_mode()?;
    execute!(stdout(), terminal::EnterAlternateScreen, cursor::Hide)?;
    Ok(())
}

fn restore_terminal() -> std::io::Result<()> {
    execute!(stdout(), terminal::LeaveAlternateScreen, cursor::Show)?;
    terminal::disable_raw_mode()?;
    Ok(())
}

fn handle_input(mode: &mut Mode, snake: &mut Snake, running: &mut bool) -> std::io::Result<()> {
    if event::poll(Duration::from_millis(0))?
        && let Event::Key(KeyEvent { code, .. }) = event::read()?
    {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => *running = false,
            KeyCode::Char('a') => *mode = Mode::Auto,
            KeyCode::Left => {
                *mode = Mode::Manual;
                snake.set_direction(LEFT);
            }
            KeyCode::Right => {
                *mode = Mode::Manual;
                snake.set_direction(RIGHT);
            }
            KeyCode::Up => {
                *mode = Mode::Manual;
                snake.set_direction(UP);
            }
            KeyCode::Down => {
                *mode = Mode::Manual;
                snake.set_direction(DOWN);
            }
            _ => {}
        }
    }
    Ok(())
}

fn handle_collision(snake: &mut Snake, out: &mut std::io::Stdout) -> std::io::Result<()> {
    execute!(
        out,
        SetBackgroundColor(Color::Red),
        terminal::Clear(terminal::ClearType::All)
    )?;
    out.flush()?;
    std::thread::sleep(Duration::from_millis(200));
    execute!(
        out,
        SetBackgroundColor(Color::Reset),
        terminal::Clear(terminal::ClearType::All),
    )?;
    snake.reset();
    Ok(())
}

fn main() -> std::io::Result<()> {
    setup_terminal()?;
    let mut out = stdout(); // one handle, reused every frame

    let (w, h) = terminal::size()?;
    let mut snake = Snake::new();
    let mut food = Food::new(w, h);
    // Create an instance of the Mode enum, start in ai mode
    let mut mode = Mode::Auto;
    let mut score: u32 = 0;
    let mut speed = Duration::from_millis(100);
    let mut running = true;

    // The game loop. Runs until we manually break out.
    // Each iteration = one frame.
    while running {
        // Non-blocking input check.
        // poll(0ms) = "is there a keypress waiting RIGHT NOW?"
        // Returns immediately. If we used event::read() directly it would
        // block here forever waiting for a key — game loop stops dead.
        handle_input(&mut mode, &mut snake, &mut running)?;

        if mode == Mode::Auto {
            snake.autopilot(food.x, food.y);
        }

        let (term_cols, term_rows) = terminal::size()?; // re-query in case of resize
        snake.update(term_cols, term_rows - 1); // h-1: keep snake out of status bar row

        if snake.check_self_collision() {
            handle_collision(&mut snake, &mut out)?;
            score = 0;
            speed = Duration::from_millis(100); // reset speed on death
        }

        // Did the head land on food?
        // We check AFTER update() so we're comparing the new head position.
        if let Some(&(hx, hy)) = snake.body.front()
            && hx == food.x
            && hy == food.y
        {
            food.respawn(w, h);
            // Grow: push a duplicate of the current tail.
            // On the next update(), the real tail pops and this duplicate
            // becomes the new tail — net result: snake is 1 longer.
            if let Some(&tail) = snake.body.back() {
                snake.body.push_back(tail);
            }
            score += 10;

            let reduction =
                u64::try_from(speed.as_millis() / 20).expect("speed reduction fits in u64");
            speed = speed
                .saturating_sub(Duration::from_millis(reduction))
                .max(Duration::from_millis(25));
        }
        // Clear last frame. Without this, the old λ stays on screen
        // and you get a trail of characters.
        // Draw
        execute!(out, terminal::Clear(terminal::ClearType::All))?;
        execute!(
            out,
            cursor::MoveTo(food.x, food.y),
            SetForegroundColor(Color::Red),
            Print(food.symbol)
        )?;
        for (i, &(x, y)) in snake.body.iter().enumerate() {
            let ch = if i == 0 { "λ" } else { "o" };
            execute!(
                out,
                cursor::MoveTo(x, y),
                SetForegroundColor(Color::Cyan),
                Print(ch)
            )?;
        }
        let mode_label = if mode == Mode::Auto {
            "AUTO (arrows to play)"
        } else {
            "MANUAL (a for auto)"
        };
        let status = format!(
            "{} | Score: {} | Speed: {}ms",
            mode_label,
            score,
            speed.as_millis()
        );
        execute!(
            out,
            cursor::MoveTo(0, h - 1),
            SetForegroundColor(Color::Yellow),
            Print(status)
        )?;
        out.flush()?;

        std::thread::sleep(speed);
    }

    restore_terminal()?;
    // execute!(out, terminal::LeaveAlternateScreen, cursor::Show)?;
    // terminal::disable_raw_mode()?;
    Ok(())
}
