//! Windows sensors and console handling.

mod mem;
mod power;
mod setup;
mod temp;

use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

pub mod cpu;
pub mod procs;
pub mod term;

pub use setup::offer_driver as setup;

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
