# onyxlearn

A terminal stopwatch and study tracker. Track time per task and per subject, see daily and weekly totals, and switch to a full-screen focus mode.

Built with Rust and [ratatui](https://github.com/ratatui/ratatui). No network access and no external dependencies at runtime.

## Build and run

```bash
cargo build --release
cargo run --release
```

## Keys

| Key | Action |
|---|---|
| `:` or `/` | Open the command bar |
| `space` | Start, pause, or resume the stopwatch |
| `s` | Stop and save the session |
| `f` | Toggle focus mode |
| `tab` | Cycle views (dashboard, tasks, stats) |
| `j` / `k` or arrows | Move selection |
| `enter` | Lock the stopwatch to the selected task |
| `d` | Toggle done (tasks view) |
| `x` | Delete task (press twice to confirm, tasks view) |
| `t` | Cycle theme |
| `esc` | Back to dashboard |
| `?` | Help |
| `q` | Quit |

## Commands

Type these after pressing `:`.

| Command | Action |
|---|---|
| `add <title>` | Create a task |
| `sub <id> <subject>` | Set a task's subject, for example `sub 2 physics` |
| `start [id]` | Lock the stopwatch to a task |
| `pause`, `resume`, `stop` | Control the clock |
| `done [id]`, `rm [id]` | Mark done or delete a task |
| `view dash\|tasks\|stats\|focus\|help` | Switch screen |
| `theme`, `focus`, `help`, `quit` | Shortcuts |

## Data

Data is saved as JSON at `$XDG_DATA_HOME/onyxlearn/store.json`, or `~/.local/share/onyxlearn/store.json` if `XDG_DATA_HOME` is not set.

If that file exists but is not valid JSON, onyxlearn exits with an error and does not overwrite it. Move the file aside and start again.

## Test

```bash
cargo test
```
