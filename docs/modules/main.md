Status: implemented (M1)

# main.rs

## Rules
- `-n <seconds>`: default 1, decimals allowed, minimum 0.1.
- Invalid or unknown arguments print usage and exit with code 2.
- Values that do not fit a `Duration` (`inf`, `nan`, `1e300`) are invalid.
- Loop: sample, render, wait. The first wait is `min(200 ms, interval)`.
- SIGINT, SIGTERM and SIGHUP end the loop promptly, even with a long interval.
- A failed write to stdout (closed terminal or pipe) ends the loop without panicking.

## Interface
- `parse_args(args: impl Iterator<Item = String>) -> Option<Duration>` (program name excluded).

## Required tests
- No arguments gives 1 s; `-n 0.5` gives 500 ms.
- `-n 0`, `-n -1`, `-n abc`, `-n inf`, `-n nan`, `-n 1e300`, `-n` without a value and unknown flags are rejected.
