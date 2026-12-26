Status: implemented (M1)

# main.rs

## Rules
- `-n <seconds>`: default 1, decimals allowed, minimum 0.1.
- `--top` adds the process lists (`procs.md`); without it no process is read.
- `--log <file>` appends every sample to a CSV file (`log.md`).
- `--peak` adds the highest temperature and power since the start (`ui.md`).
- `-h`/`--help` and `-V`/`--version` alone print to stdout and exit 0; invalid arguments print the same usage to stderr.
- `update` or `upgrade` alone updates the program (`update.md`).
- Invalid or unknown arguments print usage and exit with code 2.
- Values that do not fit a `Duration` (`inf`, `nan`, `1e300`) are invalid.
- Loop: sample, render, wait. The first wait is `min(200 ms, interval)`.
- SIGINT, SIGTERM, SIGHUP and SIGQUIT end the loop promptly, even with a long interval.
- SIGTSTP restores the terminal and stops the process; after SIGCONT a new table is drawn below.
- SIGWINCH clears the screen and repaints the last sample at once.
- Nothing is drawn while another process group owns the terminal (after `bg`).
- A failed write to stdout (closed terminal or pipe) ends the loop without panicking.

## Interface
- `parse_args(args: impl Iterator<Item = String>) -> Option<Action>`: `Monitor(Options { interval, top, peak, log })`, `Update`, `Help` or `Version` (program name excluded).

## Required tests
- No arguments gives 1 s; `-n 0.5` gives 500 ms.
- `-n 0`, `-n -1`, `-n abc`, `-n inf`, `-n nan`, `-n 1e300`, `-n` without a value and unknown flags are rejected.
