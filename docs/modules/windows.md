Status: implemented (M4); checked on real hardware

# windows/

Same screen as Linux. Shared code: `cpu.rs` (arithmetic), `gpu.rs`, `ui.rs`, `term.rs`, `main.rs`.

## Sources
- `cpu.rs`: `GetSystemTimes` (kernel time includes idle).
- `temp.rs`: PawnIO. `PawnIOLib.dll` from the real Program Files folder, embedded `IntelMSR.bin`, temperature = TjMax (MSR 0x1A2) - readout (MSR 0x1B1). Opening the driver needs administrator rights.
- `setup.rs`: when elevated, Intel and no driver, asks `[y/N]` once per start (only on a real console), downloads the pinned installer into Program Files, checks SHA-256, runs it.
- `power.rs`: PDH counter `\Energy Meter(RAPL_Package0_PKG)\Power` (milliwatts, no admin); absent or 0 gives `N/A`.
- `mem.rs`: `GlobalMemoryStatusEx`, used = total - available.
- Process lists: see `procs.md`.
- GPU: NVML from `%SystemRoot%\System32\nvml.dll` (full path, no DLL planting).

## Console (`term.rs`)
- ANSI codes enabled, echo off; modes restored on exit.
- QuickEdit off while running: a click would otherwise select text and pause all output. So text cannot be selected by dragging. Ctrl+C and window close through `ctrlc`.
- Resizes are found by polling the window size every 200 ms. No job control.

## Running elevated
- Paths come from Windows APIs, never environment variables; imports load from System32 (`/DEPENDENTLOADFLAG:0x800`).
- Shared rules (`src/cpu_temp.rs`): no rights -> hint `CPU temp: run as administrator`; not Intel -> nothing. The app never asks for elevation.

## Required tests
- `src/cpu_temp.rs`: access, hint, register decoding, yes/no. CI on Windows: SHA-256 vector and download of the pinned installer (`--ignored`).
- Arithmetic tests in `src/cpu.rs` run everywhere; CI on Windows runs the binary and `tests/install_test.ps1`.
- From Linux: `cargo clippy --all-targets --target x86_64-pc-windows-msvc`.
