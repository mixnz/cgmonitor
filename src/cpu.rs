//! CPU usage from `/proc/stat` and temperature from hwmon.

use std::fs;
use std::path::{Path, PathBuf};

use crate::mem;
use crate::rapl::PowerMeter;
use crate::ui::Reading;

const STAT_PATH: &str = "/proc/stat";
const HWMON_ROOT: &str = "/sys/class/hwmon";

/// Cumulative CPU time counters in clock ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuTimes {
    total: u64,
    idle: u64,
}

/// Reads the aggregate `cpu` line of `/proc/stat`.
pub fn parse_times(stat: &str) -> Option<CpuTimes> {
    let mut fields = stat.lines().next()?.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    // Only the first 8 fields: guest time is already included in user time.
    let values: Vec<u64> = fields
        .take(8)
        .map(|field| field.parse().ok())
        .collect::<Option<_>>()?;
    if values.len() < 8 {
        return None;
    }
    Some(CpuTimes {
        total: values.iter().sum(),
        idle: values[3] + values[4],
    })
}

/// Busy share between two samples, in percent.
pub fn usage_percent(prev: CpuTimes, cur: CpuTimes) -> Option<f32> {
    // Saturating: `iowait` may go backwards.
    let total = cur.total.saturating_sub(prev.total);
    if total == 0 {
        return None;
    }
    let busy = total.saturating_sub(cur.idle.saturating_sub(prev.idle));
    Some(100.0 * busy as f32 / total as f32)
}

/// Locates the Intel `coretemp` package temperature input.
pub fn find_temp_input(hwmon_root: &Path) -> Option<PathBuf> {
    let device = fs::read_dir(hwmon_root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|dir| read_trimmed(&dir.join("name")).as_deref() == Some("coretemp"))?;
    fs::read_dir(&device).ok()?.flatten().find_map(|entry| {
        let file = entry.file_name().into_string().ok()?;
        let prefix = file.strip_suffix("_label")?;
        (read_trimmed(&entry.path())? == "Package id 0")
            .then(|| device.join(format!("{prefix}_input")))
    })
}

/// Reads a millidegree input file as degrees Celsius.
pub fn read_temp(path: &Path) -> Option<f32> {
    let millidegrees: i32 = read_trimmed(path)?.parse().ok()?;
    Some(millidegrees as f32 / 1000.0)
}

fn read_trimmed(path: &Path) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_string())
}

/// Keeps the previous counters and the sensor path between samples.
pub struct CpuSampler {
    previous: Option<CpuTimes>,
    temp_input: Option<PathBuf>,
    power: PowerMeter,
}

impl CpuSampler {
    pub fn new() -> Self {
        Self {
            previous: None,
            temp_input: find_temp_input(Path::new(HWMON_ROOT)),
            power: PowerMeter::new(),
        }
    }

    pub fn sample(&mut self) -> Reading {
        let current = fs::read_to_string(STAT_PATH)
            .ok()
            .and_then(|stat| parse_times(&stat));
        let usage = self
            .previous
            .zip(current)
            .and_then(|(prev, cur)| usage_percent(prev, cur));
        self.previous = current;
        Reading {
            usage,
            temp: self.temp_input.as_deref().and_then(read_temp),
            memory: mem::sample(),
            power: self.power.sample(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn times(line: &str) -> CpuTimes {
        parse_times(line).expect("valid stat line")
    }

    #[test]
    fn computes_usage_between_two_samples() {
        // Guest fields (last two) must not be counted twice.
        let prev = times("cpu  100 0 100 700 100 0 0 0 50 0\ncpu0 1 2 3 4 5 6 7 8\n");
        let cur = times("cpu  130 0 120 740 110 0 0 0 80 0\n");
        assert_eq!(usage_percent(prev, cur), Some(50.0));
    }

    #[test]
    fn zero_delta_gives_none() {
        let sample = times("cpu  1 2 3 4 5 6 7 8");
        assert_eq!(usage_percent(sample, sample), None);
    }

    #[test]
    fn malformed_input_gives_none() {
        for stat in [
            "",
            "cpu0 1 2 3 4 5 6 7 8",
            "cpu 1 2 3",
            "cpu 1 2 x 4 5 6 7 8",
        ] {
            assert_eq!(parse_times(stat), None, "{stat:?}");
        }
    }

    #[test]
    fn backwards_counters_stay_in_range() {
        // iowait drops by more than the other counters grow.
        let prev = times("cpu  100 0 0 100 50 0 0 0");
        let cur = times("cpu  120 0 0 100 10 0 0 0");
        assert_eq!(usage_percent(prev, cur), None);

        // idle grows by more than the total does.
        let prev = times("cpu  100 0 0 100 0 0 0 0");
        let cur = times("cpu  90 0 0 120 0 0 0 0");
        assert_eq!(usage_percent(prev, cur), Some(0.0));
    }

    /// Fake hwmon tree, removed on drop.
    struct FakeHwmon(PathBuf);

    impl FakeHwmon {
        fn new(test: &str, files: &[(&str, &str)]) -> Self {
            let root =
                std::env::temp_dir().join(format!("cgmonitor-{}-{test}", std::process::id()));
            for (file, content) in files {
                let path = root.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, content).unwrap();
            }
            Self(root)
        }
    }

    impl Drop for FakeHwmon {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn finds_package_sensor_by_name_and_label() {
        let tree = FakeHwmon::new(
            "found",
            &[
                ("hwmon0/name", "acpitz\n"),
                ("hwmon0/temp1_input", "20000\n"),
                ("hwmon1/name", "coretemp\n"),
                ("hwmon1/temp1_label", "Core 0\n"),
                ("hwmon1/temp1_input", "41000\n"),
                ("hwmon1/temp2_label", "Package id 0\n"),
                ("hwmon1/temp2_input", "45500\n"),
            ],
        );
        let input = find_temp_input(&tree.0).expect("sensor");
        assert_eq!(input, tree.0.join("hwmon1/temp2_input"));
        assert_eq!(read_temp(&input), Some(45.5));
    }

    #[test]
    fn missing_sensor_gives_none() {
        let tree = FakeHwmon::new("missing", &[("hwmon0/name", "k10temp\n")]);
        assert_eq!(find_temp_input(&tree.0), None);
        assert_eq!(find_temp_input(&tree.0.join("absent")), None);
    }

    #[test]
    fn unreadable_temperature_gives_none() {
        let tree = FakeHwmon::new("garbage", &[("temp1_input", "oops\n")]);
        assert_eq!(read_temp(&tree.0.join("temp1_input")), None);
        assert_eq!(read_temp(&tree.0.join("absent")), None);
    }
}
