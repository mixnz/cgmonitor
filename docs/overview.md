Status: M6 done; update command added, released as v0.8.0

# Overview

## Intent
A terminal app that shows CPU and NVIDIA GPU usage and temperature, refreshed every N seconds. It must be fast and light.

## Goals
- `cgmonitor [-n seconds] [--top] [--peak] [--log file]`, default 1; decimals allowed, minimum 0.1.
- Metrics: CPU and GPU usage and temperature, RAM and VRAM, CPU and GPU power where readable, with `--top` the top 5 processes by CPU and by GPU.

## Non-goals (first version)
- Multiple GPUs, per-core usage, graphs, config files, systems other than Linux and Windows.

## Anti-goals
- Spawning external tools on each refresh.
- Noticeable CPU or memory use by the monitor itself.

## Constraints
- GPU power: some GPUs (common on laptops) report it as "not supported" through NVML.
- CPU power: RAPL `energy_uj` is readable by root only.
- Polling NVML may keep a laptop GPU from suspending (not verified).
- Memory (measured 2026-12-25): about 21 MB RSS with NVML loaded, 2.5 MB without it.
