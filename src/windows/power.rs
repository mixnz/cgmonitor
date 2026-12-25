//! CPU package power from the Windows "Energy Meter" performance counter (no admin needed).

use std::ptr;

use windows_sys::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue, PdhOpenQueryW,
};

use crate::cpu::package_watts;

/// English name, so it also works on localized Windows.
const COUNTER_PATH: &str = r"\Energy Meter(RAPL_Package0_PKG)\Power";

/// An open performance query; absent when the machine has no such meter.
pub struct PowerMeter {
    handles: Option<(PDH_HQUERY, PDH_HCOUNTER)>,
}

impl PowerMeter {
    pub fn new() -> Self {
        Self { handles: open() }
    }

    pub fn sample(&mut self) -> Option<f32> {
        let (query, counter) = self.handles?;
        // SAFETY: both handles come from a successful `open` and are still open.
        unsafe {
            if PdhCollectQueryData(query) != 0 {
                return None;
            }
            let mut value: PDH_FMT_COUNTERVALUE = std::mem::zeroed();
            if PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, ptr::null_mut(), &mut value)
                != 0
            {
                return None;
            }
            // 0 and 1 are "valid data" and "new data".
            (value.CStatus <= 1)
                .then(|| package_watts(value.Anonymous.doubleValue))
                .flatten()
        }
    }
}

impl Drop for PowerMeter {
    fn drop(&mut self) {
        if let Some((query, _)) = self.handles {
            // SAFETY: the query is open and not used again.
            unsafe { PdhCloseQuery(query) };
        }
    }
}

fn open() -> Option<(PDH_HQUERY, PDH_HCOUNTER)> {
    let path: Vec<u16> = COUNTER_PATH.encode_utf16().chain(Some(0)).collect();
    // SAFETY: `path` is NUL-terminated and the out pointers are valid.
    unsafe {
        let mut query: PDH_HQUERY = std::mem::zeroed();
        if PdhOpenQueryW(ptr::null(), 0, &mut query) != 0 {
            return None;
        }
        let mut counter: PDH_HCOUNTER = std::mem::zeroed();
        if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
            PdhCloseQuery(query);
            return None;
        }
        Some((query, counter))
    }
}
