Status: implemented (M1)

# ui.rs

## Layout
```
      Usage    Temp            Memory   Power
CPU    23 %   45 °C    6.4 / 32.0 GiB    15 W
GPU     5 %   41 °C    0.4 /  8.0 GiB     N/A
```

## Rules
- Redraw in place with ANSI codes to avoid flicker.
- While running: cursor hidden, line wrapping off (narrow terminals cut rows), keyboard echo off, Ctrl+S flow control off (it would freeze the screen).
- All three are restored on exit and suspend (`term.rs`); typed input is discarded.
- Missing values show `N/A`, keeping columns aligned.
- Temperatures, peaks included, are yellow from 75 °C and red from 85 °C as displayed; `NO_COLOR` (non-empty) turns that off.

## Interface
- `Reading { usage, temp, power: Option<f32>, memory: Option<Memory> }`: one row of values; `Memory { used, total }` in bytes.
- `render(&Screen) -> String`: the table, the peaks, the process lists (`procs.md`) and the hint, each line ending in clear-to-end-of-line.
- `Peaks::update(cpu, gpu)` keeps the highest temperature and power; with `--peak` they are two lines under the table, in the same columns:
```
Peak CPU      72 °C                      48 W
Peak GPU      83 °C                     175 W
```
- A redraw also clears below, so a screen that got shorter leaves nothing behind.

## Required tests
- `python3 tests/terminal_test.py` (needs a release build, run by CI): echo, Ctrl+S, wrapping, Ctrl+Z, resume, Ctrl+C, Ctrl+\, process lists and their length.
- Rendering with all values, and with `None` values, keeps the columns aligned.
