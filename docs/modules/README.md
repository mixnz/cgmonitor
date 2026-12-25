Status: implemented (M1)

# Modules

Data flow: `cpu.rs` (with `mem.rs`) and `gpu.rs` produce samples, `main.rs` drives the loop, `ui.rs` formats them.

- `main.md` - argument parsing, loop, exit
- `cpu.md` - CPU usage and temperature
- `mem.md` - system memory
- `rapl.md` - CPU power
- `gpu.md` - NVIDIA GPU usage and temperature
- `ui.md` - screen layout and terminal control (`ui.rs`, `term.rs`)
