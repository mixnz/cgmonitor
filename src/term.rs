//! Escape codes and events shared by all platforms.

/// Hides the cursor and turns line wrapping off, so narrow terminals cut rows instead.
pub const ENTER: &str = "\x1b[?25l\x1b[?7l";
/// Clears the screen: after a resize the old table may have been re-wrapped.
pub const CLEAR: &str = "\x1b[H\x1b[2J";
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
