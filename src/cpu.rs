//! CPU arithmetic shared by all platforms.

/// Anything above this is not a real package reading.
#[cfg(any(windows, test))]
const MAX_PACKAGE_WATTS: f64 = 2000.0;

/// Cumulative CPU time counters in clock ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuTimes {
    total: u64,
    idle: u64,
}

impl CpuTimes {
    pub fn new(total: u64, idle: u64) -> Self {
        Self { total, idle }
    }

    /// Time of all cores, busy and idle.
    pub fn total(&self) -> u64 {
        self.total
    }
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

/// Counters from `GetSystemTimes`, where kernel time already includes idle time.
#[cfg(any(windows, test))]
pub fn from_system_times(idle: u64, kernel: u64, user: u64) -> CpuTimes {
    CpuTimes::new(kernel.saturating_add(user), idle)
}

/// CPU package power from the Windows energy meter, which reports milliwatts.
#[cfg(any(windows, test))]
pub fn package_watts(milliwatts: f64) -> Option<f32> {
    let watts = milliwatts / 1000.0;
    // Some machines list the meter but only ever report 0.
    (watts > 0.0 && watts <= MAX_PACKAGE_WATTS).then_some(watts as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_times_count_idle_once() {
        let prev = from_system_times(700, 800, 100);
        // 100 ticks of kernel+user, 40 of them idle.
        let cur = from_system_times(740, 860, 140);
        assert_eq!(usage_percent(prev, cur), Some(60.0));
    }

    #[test]
    fn package_power_is_converted_to_watts() {
        assert_eq!(package_watts(44_106.29), Some(44.10629));
    }

    #[test]
    fn meter_without_a_reading_gives_none() {
        for milliwatts in [0.0, -1.0, f64::NAN, f64::INFINITY, 3_000_000.0] {
            assert_eq!(package_watts(milliwatts), None, "{milliwatts}");
        }
    }
}
