//! Windows sensors and console handling.

mod mem;
mod power;
mod setup;
mod temp;

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemDirectoryW};

pub mod cpu;
pub mod procs;
pub mod term;

pub use setup::offer_driver as setup;

/// The local date and time, for the log.
pub fn local_time() -> String {
    // SAFETY: `SYSTEMTIME` is plain data, filled in by the call.
    let now = unsafe {
        let mut now: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut now);
        now
    };
    crate::log::timestamp(
        now.wYear.into(),
        now.wMonth.into(),
        now.wDay.into(),
        now.wHour.into(),
        now.wMinute.into(),
        now.wSecond.into(),
    )
}

/// Full path of a file in System32, asked from Windows rather than the environment.
pub fn system_file(name: &str) -> String {
    let mut buffer = [0u16; 260];
    // SAFETY: the length passed matches the buffer.
    let length = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    let folder = String::from_utf16_lossy(&buffer[..length.min(buffer.len())]);
    format!(r"{folder}\{name}")
}

/// NUL-terminated UTF-16, as the Windows API expects.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
