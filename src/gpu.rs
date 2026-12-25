//! NVIDIA GPU usage and temperature through NVML.

use std::ffi::OsStr;

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;

use crate::ui::{Memory, Reading};

// The unversioned name only exists when the NVML development package is installed.
#[cfg(unix)]
fn library() -> String {
    "libnvidia-ml.so.1".to_string()
}

// A full path, so a planted `nvml.dll` next to the program is never loaded.
#[cfg(windows)]
fn library() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    format!(r"{root}\System32\nvml.dll")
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
}
