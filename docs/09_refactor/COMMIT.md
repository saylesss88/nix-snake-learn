# Commit 09 — `refactor: extract functions and add panic hook`

```
git commit -m "refactor: extract functions and add panic hook"
```

`cargo run` → identical behavior to commit 08. This commit is about structure, not features.

## What changed and why

### Extract `setup_terminal` / `restore_terminal`

`main()` now reads like a high-level script:
```
setup → init state → loop → restore
```
instead of inline crossterm calls cluttering everything. Also:
`restore_terminal` is now a named function we can call from the panic hook.

### Extract `handle_input`, `handle_collision`, `draw_game`

Each function has one job. When something breaks you know exactly
where to look. `draw_game` in particular is now easy to replace — swap
it for a different renderer without touching the game logic.

### `queue!` instead of `execute!` in `draw_game`

`execute!` flushes after every command (one syscall each).
`queue!` buffers everything; `out.flush()` at the end = one syscall
for the entire frame. Less flicker, better performance.

### Panic hook — the real bug fix

```rust
let original_hook = std::panic::take_hook();
std::panic::set_hook(Box::new(move |info| {
    let _ = restore_terminal();
    original_hook(info);
}));
```

Every previous commit had this bug: if the program panicked (say,
a future change causes an `expect` to fire), the terminal would be
left in raw mode. The user's shell becomes unusable — they type but
see nothing, Ctrl+C does nothing. They have to close the terminal
and open a new one.

`std::panic::take_hook()` removes the current panic handler and
returns it. We install a new one that calls `restore_terminal()` first,
then delegates to the original (which prints the panic message).

`let _ = restore_terminal()` ignores the `Result` — we're already
panicking and can't do anything useful with an I/O error.

`move |info|` captures `original_hook` by value (moves it into the
closure). Closures that outlive their scope (this one is stored in the
panic infrastructure indefinitely) must own their captured data, not
borrow it.

## Refactoring rule of thumb

Extract a function when:
1. You find yourself writing the same block twice
2. A block has a distinct, nameable purpose
3. `main()` is getting too long to read at a glance

Don't extract for its own sake — 9 tiny functions is often worse
than 2 medium ones. Here each function earns its existence.
