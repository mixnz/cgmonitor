//! NVIDIA GPU usage and temperature through NVML.

#[cfg(unix)]
use std::collections::HashMap;
use std::ffi::OsStr;
#[cfg(unix)]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
#[cfg(unix)]
use nvml_wrapper::enums::device::UsedGpuMemory;
#[cfg(unix)]
use nvml_wrapper::error::NvmlError;

#[cfg(unix)]
use crate::procs::GpuUse;
use crate::ui::{Memory, Reading};

/// How far back process utilization samples are taken into account.
#[cfg(unix)]
const UTILIZATION_WINDOW: Duration = Duration::from_secs(2);

// The unversioned name only exists when the NVML development package is installed.
#[cfg(unix)]
fn library() -> String {
    "libnvidia-ml.so.1".to_string()
}

// A full path, so a planted `nvml.dll` next to the program is never loaded.
#[cfg(windows)]
fn library() -> String {
    crate::platform::system_file("nvml.dll")
}

/// NVML handle; empty when the library or driver is unavailable.
pub struct Gpu {
    nvml: Option<Nvml>,
}

impl Gpu {
    pub fn new() -> Self {
        Self::from_library(&library())
    }

    pub fn from_library(name: &str) -> Self {
        Self {
            nvml: Nvml::builder().lib_path(OsStr::new(name)).init().ok(),
        }
    }

    /// Processes on the first GPU; `None` when they cannot be listed.
    #[cfg(unix)]
    pub fn processes(&self) -> Option<Vec<GpuUse>> {
        let device = self.nvml.as_ref()?.device_by_index(0).ok()?;
        let compute = device.running_compute_processes();
        let graphics = device.running_graphics_processes();
        if compute.is_err() && graphics.is_err() {
            return None;
        }
        // A process can be in both lists.
        let mut memory: HashMap<u32, Option<u64>> = HashMap::new();
        for process in compute
            .into_iter()
            .flatten()
            .chain(graphics.into_iter().flatten())
        {
            let used = match process.used_gpu_memory {
                UsedGpuMemory::Used(bytes) => Some(bytes),
                UsedGpuMemory::Unavailable => None,
            };
            let entry = memory.entry(process.pid).or_default();
            *entry = (*entry).max(used);
        }
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|now| now.saturating_sub(UTILIZATION_WINDOW).as_micros() as u64);
        // The latest sample of each process; idle ones have none.
        let mut latest: HashMap<u32, (u64, u32)> = HashMap::new();
        let supported = match device.process_utilization_stats(since) {
            Ok(samples) => {
                for sample in samples {
                    let entry = latest.entry(sample.pid).or_default();
                    if sample.timestamp >= entry.0 {
                        *entry = (sample.timestamp, sample.sm_util);
                    }
                }
                true
            }
            Err(NvmlError::NotFound) => true,
            Err(_) => false,
        };
        let uses = memory.into_iter().map(|(pid, memory)| GpuUse {
            pid,
            usage: supported.then(|| {
                latest
                    .get(&pid)
                    .map_or(0.0, |&(_, util)| util.min(100) as f32)
            }),
            memory,
        });
        Some(uses.collect())
    }

    /// Samples the first GPU; each failed read empties only its own value.
    pub fn sample(&self) -> Reading {
        let Some(device) = self
            .nvml
            .as_ref()
            .and_then(|nvml| nvml.device_by_index(0).ok())
        else {
            return Reading::default();
        };
        Reading {
            usage: device
                .utilization_rates()
                .ok()
                .map(|rates| rates.gpu as f32),
            temp: device
                .temperature(TemperatureSensor::Gpu)
                .ok()
                .map(|degrees| degrees as f32),
            memory: device.memory_info().ok().map(|info| Memory {
                used: info.used,
                total: info.total,
            }),
            // NVML reports milliwatts.
            power: device.power_usage().ok().map(|mw| mw as f32 / 1000.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_library_gives_empty_reading() {
        let gpu = Gpu::from_library("libcgmonitor-absent.so");
        assert_eq!(gpu.sample(), Reading::default());
    }

    #[cfg(unix)]
    #[test]
    fn missing_library_gives_no_process_list() {
        let gpu = Gpu::from_library("libcgmonitor-absent.so");
        assert_eq!(gpu.processes(), None);
    }
}
