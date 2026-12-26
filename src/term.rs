//! Escape codes and events shared by all platforms.

/// Hides the cursor and turns line wrapping off, so narrow terminals cut rows instead.
pub const ENTER: &str = "\x1b[?25l\x1b[?7l";
/// Clears the screen: after a resize the old table may have been re-wrapped.
pub const CLEAR: &str = "\x1b[H\x1b[2J";
/// Erases whatever a taller screen left under the new one.
pub const CLEAR_BELOW: &str = "\x1b[J";
/// Undoes `ENTER`.
pub const LEAVE: &str = "\x1b[?7h\x1b[?25h";

#[derive(Debug, Clone, Copy, PartialEq)]
// Windows has no job control, so it never suspends or resumes.
#[cfg_attr(windows, allow(dead_code))]
pub enum Event {
    Stop,
    Suspend,
    Resume,
    Resize,
}

// Console mode bits from `wincon.h`, declared here so the arithmetic is testable anywhere.
#[cfg(any(windows, test))]
const ENABLE_ECHO_INPUT: u32 = 0x4;
#[cfg(any(windows, test))]
const ENABLE_QUICK_EDIT_MODE: u32 = 0x40;
#[cfg(any(windows, test))]
pub const ENABLE_EXTENDED_FLAGS: u32 = 0x80;

/// Input mode while running: no echo, and no QuickEdit, which pauses all output
/// as soon as the window is clicked.
#[cfg(any(windows, test))]
pub fn quiet_input_mode(mode: u32) -> u32 {
    (mode & !(ENABLE_ECHO_INPUT | ENABLE_QUICK_EDIT_MODE)) | ENABLE_EXTENDED_FLAGS
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROCESSED_AND_LINE: u32 = 0x3;
    const ECHO: u32 = 0x4;
    const QUICK_EDIT: u32 = 0x40;
    const EXTENDED_FLAGS: u32 = 0x80;

    #[test]
    fn quiet_input_turns_off_echo_and_quick_edit() {
        let mode = quiet_input_mode(PROCESSED_AND_LINE | ECHO | QUICK_EDIT);
        // QuickEdit only changes when the extended flags bit is set too.
        assert_eq!(mode, PROCESSED_AND_LINE | EXTENDED_FLAGS);
    }
}
