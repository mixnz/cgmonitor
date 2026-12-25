Status: implemented (M3); checked as root on real hardware

# rapl.rs

## Rules
- Domain: the `/sys/class/powercap/intel-rapl:*` directory named `package-0`, located once.
- Power = delta of `energy_uj` over elapsed time; wraps at `max_energy_range_uj`.
- Above 2000 W is treated as a counter reset (`None`).
- `energy_uj` is root-only by default: `None`, never ask for privileges. Shown on the CPU row.

## Interface
- `find_package(powercap_root: &Path) -> Option<PathBuf>`, `watts(previous, current, range, elapsed) -> Option<f32>`.
- `PowerMeter::new()`, `PowerMeter::sample(&mut self) -> Option<f32>`.

## Required tests
- Energy over time, wraparound, counter reset and zero interval, domain lookup on a fake tree.
