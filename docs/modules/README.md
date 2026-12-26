Status: implemented (M1)

# Modules

Linux code is in `src/linux/` (`cpu`, `mem`, `rapl`, `term`), Windows code in `src/windows/`.

Data flow: `cpu.rs` (with `mem.rs`) and `gpu.rs` produce samples, `main.rs` drives the loop, `ui.rs` formats them. `procs.rs` ranks the processes listed under the table.

- `main.md` - argument parsing, loop, exit
- `cpu.md` - CPU usage and temperature
- `mem.md` - system memory
- `rapl.md` - CPU power (Linux)
- `windows.md` - Windows sensors and console
- `gpu.md` - NVIDIA GPU usage and temperature
- `procs.md` - top CPU and GPU processes
- `update.md` - `cgmonitor update`
- `log.md` - `--log` CSV file
- `ui.md` - screen layout and terminal control (`ui.rs`, `term.rs`)
