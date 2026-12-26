Status: implemented (M1)

# gpu.rs

## Rules
- Initialize NVML once through `nvml-wrapper`, loading `libnvidia-ml.so.1`.
- Device index 0 only.
- Power: `power_usage()` (milliwatts); unsupported GPUs give `None`.
- VRAM: `memory_info()` (NVML v2, `used` excludes driver-reserved memory), shown on the GPU row.
- Usage: `utilization_rates().gpu` (share of time a kernel was running).
- Temperature: GPU core sensor, degrees Celsius.
- No library, driver or device: both values are `None`. A failed read affects only that value.

## Interface
- `Gpu::processes()` (Linux): see `procs.md`.
- `Gpu::new()`, `Gpu::from_library(name: &str)`, `Gpu::sample(&self) -> Reading`.

## Required tests
- Without NVML the sample is all `None` and nothing panics.
- Real readings are checked manually on real hardware.
