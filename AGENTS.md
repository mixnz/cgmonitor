Status: active

# cgmonitor

Lightweight terminal monitor for CPU and NVIDIA GPU usage and temperature, written in Rust.

Read `docs/README.md` first.

Hard rules:
- Read sensors directly (`/proc`, `/sys`, NVML); never spawn `nvidia-smi` or `sensors`.
- A missing sensor or GPU shows `N/A`; it never stops the app.
- Never commit personal information or details of a developer's machines (hardware models, hostnames, paths, memory sizes, measurements). Commit authorship and the LICENSE holder are the only exceptions.
