//! CPU usage from `GetSystemTimes`, temperature through PawnIO when it is usable.

use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::GetSystemTimes;

use super::mem;
use super::power::PowerMeter;
use super::temp::{Sensor, current_access};
use crate::cpu::{CpuTimes, from_system_times, usage_percent};
use crate::cpu_temp::{Access, hint};
use crate::ui::Reading;

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

pub(super) fn read_times() -> Option<CpuTimes> {
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut idle, mut kernel, mut user) = (zero, zero, zero);
    // SAFETY: the three pointers refer to live `FILETIME` values.
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0;
    ok.then(|| from_system_times(ticks(idle), ticks(kernel), ticks(user)))
}

/// Keeps the previous counters and the power meter between samples.
pub struct CpuSampler {
    previous: Option<CpuTimes>,
    power: PowerMeter,
    access: Access,
    sensor: Option<Sensor>,
}

impl CpuSampler {
    pub fn new() -> Self {
        let access = current_access();
        Self {
            previous: None,
            power: PowerMeter::new(),
            access,
            sensor: (access == Access::Available).then(Sensor::open).flatten(),
        }
    }

    pub fn hint(&self) -> Option<&'static str> {
        hint(self.access)
    }

    pub fn sample(&mut self) -> Reading {
        let current = read_times();
        let usage = self
            .previous
            .zip(current)
            .and_then(|(prev, cur)| usage_percent(prev, cur));
        self.previous = current;
        Reading {
            usage,
            temp: self.sensor.as_ref().and_then(Sensor::sample),
            memory: mem::sample(),
            power: self.power.sample(),
        }
    }
}
