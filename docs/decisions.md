Status: active

# Decisions

- 2026-12-25: Rust, chosen over C (lightest, harder to extend safely) and Python (no install, about 20 MB RAM, slower start). Reason: future extension. By: owner.
- 2026-12-25: VRAM, RAM and power are deferred to a later milestone. By: owner.
- 2026-12-25: Plain ANSI output, not `ratatui`. Reason: four values need no TUI framework; revisit for graphs. By: author, approved by owner.
- 2026-12-25: Parse `-n` with `std::env`, no argument-parsing crate. Reason: one option. By: author, approved by owner.
- 2026-12-25: Second sample after at most 200 ms, so CPU usage does not stay `N/A` for a long interval. By: author, approved by owner.
- 2026-12-25: `ctrlc` with `termination`, so SIGTERM and SIGHUP also restore the cursor. By: author, approved by owner.
- 2026-12-25: MIT license; keep the branch name `master`. By: owner.
- 2026-12-25: Release on `v*` tags, Linux x86_64 glibc only. Reason: the owner controls when to release; musl cannot load NVML. By: author, approved by owner.
- 2026-12-25: Memory is a third column (RAM on the CPU row, VRAM on the GPU row); power moves to M3. By: owner.
- 2026-12-25: `signal-hook` and `libc` replace `ctrlc`. Reason: Ctrl+Z, Ctrl+\ and keyboard echo need handling too. By: author.
- 2026-12-25: `install.sh` installs to `/usr/local/bin` by default, so `sudo cgmonitor` finds it. By: owner.
- 2026-12-25: Power column: GPU through NVML, CPU through RAPL only when readable; the app never asks for root; no estimated values. By: owner.
- 2026-12-25: Windows version: direct API through `windows-sys`; CPU temperature stays `N/A` instead of requiring a driver. By: owner.
- 2026-12-25: Windows CPU temperature through PawnIO, after a spike matched another monitoring tool. The module is embedded; the driver is downloaded only after consent; the app never elevates itself. By: owner.
- 2026-12-26: Top 5 lists by CPU and by GPU, one row per process, always shown, shrinking with the window. By: owner.
- 2026-12-26: Windows per-process GPU data from the `GPU Engine` and `GPU Process Memory` counters (`Local Usage`), filtered to NVIDIA adapters through DXGI. Reason: NVML gives no memory there; `Dedicated Usage` was wrong on real hardware. By: author, design approved by owner.
- 2026-12-26: `cgmonitor update` runs the published installer instead of downloading in Rust. Reason: no HTTP or archive crates; checksum and `sudo` handling stay in one place. By: owner.
- 2026-12-26: The process lists are hidden unless `--top` is given, replacing "always shown". By: owner.
- 2026-12-26: Peak temperature and power behind `--peak`, keeping the default screen small. By: author, following the choice made for `--top`.
- 2026-12-26: `--log` writes CSV, leaving the non-goal "logging" behind. By: owner.
