Status: implemented (M1)

# cpu.rs

## Usage
- From the `cpu` line of `/proc/stat`, using the delta between two samples.
- `total` = sum of the first 8 fields (guest time is already in user); `idle` = idle + iowait.
- `usage = 100 * (total_delta - idle_delta) / total_delta`.
- The first sample has no delta, so usage is `None`.

## Temperature
- Find the `/sys/class/hwmon/*` whose `name` is `coretemp` once at startup.
- Read the input labelled `Package id 0` (millidegrees Celsius).
- Other CPU drivers (e.g. AMD `k10temp`) are not supported yet.

## Interface
- `parse_times(stat: &str) -> Option<CpuTimes>`, `usage_percent(prev, cur: CpuTimes) -> Option<f32>`.
- `find_temp_input(hwmon_root: &Path) -> Option<PathBuf>`, `read_temp(path: &Path) -> Option<f32>`.
- `CpuSampler::new()`, `CpuSampler::sample(&mut self) -> Reading`.
- A counter that goes backwards (possible for `iowait`) must not underflow; usage stays in 0..=100.

## Required tests
- Usage from two known `/proc/stat` lines; zero delta and malformed input give `None`; backwards counters stay in range.
- Sensor lookup on a fake hwmon tree: found by name and label; missing gives `None`.
