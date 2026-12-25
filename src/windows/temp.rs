//! CPU package temperature through the PawnIO driver (Intel, administrator only).

use std::ffi::{CStr, c_void};
use std::path::PathBuf;
use std::{ptr, slice};

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, IsUserAnAdmin, SHGetKnownFolderPath};

use super::wide;
use crate::cpu_temp::{Access, access, package_temp};

/// Official signed module (LGPL-2.1-or-later), see `assets/pawnio/README.md`.
const INTEL_MSR: &[u8] = include_bytes!("../../assets/pawnio/IntelMSR.bin");
const MSR_TEMPERATURE_TARGET: u64 = 0x1a2;
const MSR_PACKAGE_THERM_STATUS: u64 = 0x1b1;

type Open = unsafe extern "system" fn(*mut HANDLE) -> i32;
type Load = unsafe extern "system" fn(HANDLE, *const u8, usize) -> i32;
type Execute = unsafe extern "system" fn(
    HANDLE,
    *const u8,
    *const u64,
    usize,
    *mut u64,
    usize,
    *mut usize,
) -> i32;
type Close = unsafe extern "system" fn(HANDLE) -> i32;

/// The real "Program Files" folder, not one taken from an environment variable:
/// this process may be elevated and loads a DLL from there.
pub fn program_files() -> Option<PathBuf> {
    let mut raw: *mut u16 = ptr::null_mut();
    // SAFETY: on success `raw` is a NUL-terminated string that we free below.
    unsafe {
        let result = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, ptr::null_mut(), &mut raw);
        let path = (result == 0).then(|| {
            let length = (0..).take_while(|&i| *raw.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(slice::from_raw_parts(raw, length)))
        });
        CoTaskMemFree(raw.cast::<c_void>());
        path
    }
}

fn library_path() -> Option<PathBuf> {
    Some(program_files()?.join("PawnIO").join("PawnIOLib.dll"))
}

fn is_intel() -> bool {
    let vendor = std::arch::x86_64::__cpuid(0);
    // "GenuineIntel"
    (vendor.ebx, vendor.edx, vendor.ecx) == (0x756e_6547, 0x4965_6e69, 0x6c65_746e)
}

pub fn current_access() -> Access {
    // SAFETY: no preconditions.
    let elevated = unsafe { IsUserAnAdmin() } != 0;
    let installed = library_path().is_some_and(|path| path.is_file());
    access(is_intel(), elevated, installed)
}

/// An open driver handle with the Intel module loaded.
pub struct Sensor {
    handle: HANDLE,
    execute: Execute,
    close: Close,
    target: u64,
}

impl Sensor {
    pub fn open() -> Option<Self> {
        let path = wide(library_path()?.to_str()?);
        // SAFETY: a full, NUL-terminated path; dependencies come from its folder or System32.
        // The four symbols have the signatures declared in `PawnIOLib.h`.
        unsafe {
            let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
            let library = LoadLibraryExW(path.as_ptr(), ptr::null_mut(), flags);
            if library.is_null() {
                return None;
            }
            let symbol = |name: &CStr| GetProcAddress(library, name.as_ptr().cast());
            let open: Open = std::mem::transmute(symbol(c"pawnio_open")?);
            let load: Load = std::mem::transmute(symbol(c"pawnio_load")?);
            let execute: Execute = std::mem::transmute(symbol(c"pawnio_execute")?);
            let close: Close = std::mem::transmute(symbol(c"pawnio_close")?);

            let mut handle: HANDLE = ptr::null_mut();
            if open(&mut handle) != 0 {
                return None;
            }
            // From here on `Drop` closes the handle.
            let mut sensor = Self {
                handle,
                execute,
                close,
                target: 0,
            };
            if load(handle, INTEL_MSR.as_ptr(), INTEL_MSR.len()) != 0 {
                return None;
            }
            sensor.target = sensor.read_msr(MSR_TEMPERATURE_TARGET)?;
            Some(sensor)
        }
    }

    fn read_msr(&self, register: u64) -> Option<u64> {
        let mut value = 0u64;
        let mut returned = 0usize;
        // SAFETY: one input and one output element, matching the sizes passed.
        let result = unsafe {
            (self.execute)(
                self.handle,
                c"ioctl_read_msr".as_ptr().cast(),
                &register,
                1,
                &mut value,
                1,
                &mut returned,
            )
        };
        (result == 0 && returned == 1).then_some(value)
    }

    pub fn sample(&self) -> Option<f32> {
        package_temp(self.target, self.read_msr(MSR_PACKAGE_THERM_STATUS)?)
    }
}

impl Drop for Sensor {
    fn drop(&mut self) {
        // SAFETY: the handle is open and not used again.
        unsafe { (self.close)(self.handle) };
    }
}
