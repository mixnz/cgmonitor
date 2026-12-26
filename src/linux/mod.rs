//! Linux sensors and terminal handling.

mod mem;
mod rapl;

pub mod cpu;
pub mod procs;
pub mod term;

/// The local date and time, for the log.
pub fn local_time() -> String {
    // SAFETY: `time` accepts null; `localtime_r` fills the zeroed struct it is given.
    let now = unsafe {
        let seconds = libc::time(std::ptr::null_mut());
        let mut now: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut now);
        now
    };
    crate::log::timestamp(
        now.tm_year + 1900,
        now.tm_mon as u32 + 1,
        now.tm_mday as u32,
        now.tm_hour as u32,
        now.tm_min as u32,
        now.tm_sec as u32,
    )
}

/// Nothing to set up on Linux.
pub fn setup() {}
