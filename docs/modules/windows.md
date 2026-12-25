Status: implemented (M4); compiles and lints, not yet run on a real machine

# windows/

Same screen as Linux. Shared code: `cpu.rs` (arithmetic), `gpu.rs`, `ui.rs`, `term.rs`, `main.rs`.

## Sources
- `cpu.rs`: `GetSystemTimes` (kernel time includes idle). Temperature is always `N/A`: it needs a kernel driver.
- `power.rs`: PDH counter `\Energy Meter(RAPL_Package0_PKG)\Power` (milliwatts, no admin); absent or 0 gives `N/A`.
- `mem.rs`: `GlobalMemoryStatusEx`, used = total - available.
- GPU: NVML from `%SystemRoot%\System32\nvml.dll` (full path, no DLL planting).

## Console (`term.rs`)
- ANSI codes enabled, echo off; modes restored on exit. Ctrl+C and window close through `ctrlc`.
- Resizes are found by polling the window size every 200 ms. No job control.

## Required tests
- Arithmetic tests in `src/cpu.rs` run everywhere; CI on Windows runs the binary and `tests/install_test.ps1`.
- From Linux: `cargo clippy --all-targets --target x86_64-pc-windows-msvc`.
