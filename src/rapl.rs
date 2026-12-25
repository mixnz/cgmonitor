//! CPU package power from the RAPL energy counter.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const POWERCAP_ROOT: &str = "/sys/class/powercap";
/// Anything above this is a counter reset, not a real reading.
const MAX_WATTS: f64 = 2000.0;

/// Locates the RAPL domain of the first CPU package.
pub fn find_package(powercap_root: &Path) -> Option<PathBuf> {
    fs::read_dir(powercap_root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|dir| {
            let msr = dir
                .file_name()
                .and_then(|file| file.to_str())
                .is_some_and(|file| file.starts_with("intel-rapl:"));
            msr && fs::read_to_string(dir.join("name")).is_ok_and(|name| name.trim() == "package-0")
        })
}

/// Average power between two readings of a microjoule counter that wraps at `range`.
pub fn watts(previous: u64, current: u64, range: u64, elapsed: Duration) -> Option<f32> {
    let used = if current >= previous {
        current - previous
    } else {
        range.checked_sub(previous)?.checked_add(current)?
    };
    let watts = used as f64 / 1e6 / elapsed.as_secs_f64();
    (watts.is_finite() && watts <= MAX_WATTS).then_some(watts as f32)
}

fn read_counter(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Power of the CPU package. Reading the energy counter needs root by default.
pub struct PowerMeter {
    package: Option<PathBuf>,
    previous: Option<(u64, Instant)>,
}

impl PowerMeter {
    pub fn new() -> Self {
        Self {
            package: find_package(Path::new(POWERCAP_ROOT)),
            previous: None,
        }
    }

    /// `None` on the first call and whenever the counter cannot be read.
    pub fn sample(&mut self) -> Option<f32> {
        let package = self.package.as_deref()?;
        let current =
            read_counter(&package.join("energy_uj")).map(|energy| (energy, Instant::now()));
        let power = self
            .previous
            .zip(current)
            .and_then(|((before, then), (after, now))| {
                let range = read_counter(&package.join("max_energy_range_uj"))?;
                watts(before, after, range, now.duration_since(then))
            });
        self.previous = current;
        power
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const SECOND: Duration = Duration::from_secs(1);
    const RANGE: u64 = 262_143_328_850;

    #[test]
    fn power_is_energy_over_time() {
        assert_eq!(watts(1_000_000, 16_000_000, RANGE, SECOND), Some(15.0));
        assert_eq!(
            watts(0, 5_000_000, RANGE, Duration::from_millis(500)),
            Some(10.0)
        );
    }

    #[test]
    fn counter_wraparound_is_handled() {
        assert_eq!(
            watts(RANGE - 4_000_000, 6_000_000, RANGE, SECOND),
            Some(10.0)
        );
    }

    #[test]
    fn impossible_values_give_none() {
        assert_eq!(watts(1, 2, RANGE, Duration::ZERO), None);
        // A counter reset (system sleep) looks like a wrap over the whole range.
        assert_eq!(watts(5_000_000, 1_000_000, RANGE, SECOND), None);
        assert_eq!(watts(RANGE + 1, 0, RANGE, SECOND), None);
    }

    #[test]
    fn finds_the_first_package_domain() {
        let root = std::env::temp_dir().join(format!("cgmonitor-rapl-{}", std::process::id()));
        for (dir, name) in [
            ("intel-rapl-mmio:0", "package-0"),
            ("intel-rapl:0:0", "core"),
            ("intel-rapl:1", "psys"),
            ("intel-rapl:0", "package-0"),
        ] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("name"), format!("{name}\n")).unwrap();
        }
        let found = find_package(&root);
        let absent = find_package(&root.join("absent"));
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, Some(root.join("intel-rapl:0")));
        assert_eq!(absent, None);
    }
}
