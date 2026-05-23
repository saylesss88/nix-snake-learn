use crossterm::{
    cursor, execute,
    style::{Color, Print, SetForegroundColor},
    terminal,
};
use std::io::{stdout, Write};
use std::time::Duration;

// i16 because deltas can be -1 (left, up).
type Direction = (i16, i16);

const RIGHT: Direction = (1, 0);

fn main() -> std::io::Result<()> {
    terminal::enable_raw_mode()?;
    let mut out = stdout(); // one handle, reused every frame
    execute!(out, terminal::EnterAlternateScreen, cursor::Hide)?;

    let (width, height) = terminal::size()?;
    let mut x: u16 = 0;
    let mut y: u16 = height / 2;
    let dir: Direction = RIGHT;

    // The game loop. Runs until we manually break out.
    // Each iteration = one frame.
    loop {
        // Clear last frame. Without this, the old λ stays on screen
        // and you get a trail of characters.
        execute!(out, terminal::Clear(terminal::ClearType::All))?;

        execute!(
            out,
            cursor::MoveTo(x, y),
            SetForegroundColor(Color::Cyan),
            Print("λ"),
        )?;

        // flush() sends all buffered output to the terminal right now.
        // Without this, output might sit in an internal buffer and never appear.
        out.flush()?;

        let next_x = (i32::from(x) + i32::from(dir.0)).rem_euclid(i32::from(width));
        let next_y = (i32::from(y) + i32::from(dir.1)).rem_euclid(i32::from(height));

        // Safe: rem_euclid guarantees [0, width] which fits in u16
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        {
            x = next_x as u16;
            y = next_y as u16;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}
