//! Console modes, close requests and resizes.

use std::io;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Console::{
    CONSOLE_SCREEN_BUFFER_INFO, ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
    FlushConsoleInputBuffer, GetConsoleMode, GetConsoleScreenBufferInfo, GetStdHandle,
    STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetConsoleMode,
};

use crate::term::{ENABLE_EXTENDED_FLAGS, Event, quiet_input_mode};

/// Windows has no resize signal, so the window size is polled.
const RESIZE_POLL: Duration = Duration::from_millis(200);

/// Forwards Ctrl+C, window close and resizes as events through a channel.
pub fn events() -> io::Result<Receiver<Event>> {
    let (sender, receiver) = mpsc::channel();
    let stop = sender.clone();
    ctrlc::set_handler(move || {
        let _ = stop.send(Event::Stop);
    })
    .map_err(io::Error::other)?;
    thread::spawn(move || {
        let mut size = window_size();
        loop {
            thread::sleep(RESIZE_POLL);
            let current = window_size();
            if current != size {
                size = current;
                if sender.send(Event::Resize).is_err() {
                    break;
                }
            }
        }
    });
    Ok(receiver)
}

/// Width and height of the visible window; `None` when stdout is not a console.
fn window_size() -> Option<(i16, i16)> {
    // SAFETY: plain data filled by the call; an invalid handle only makes it fail.
    unsafe {
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        let ok = GetConsoleScreenBufferInfo(GetStdHandle(STD_OUTPUT_HANDLE), &mut info) != 0;
        let window = info.srWindow;
        ok.then(|| (window.Right - window.Left, window.Bottom - window.Top))
    }
}

/// Lines in the visible window; `None` when stdout is not a console.
pub fn height() -> Option<u16> {
    let (_, last_row) = window_size()?;
    u16::try_from(last_row)
        .ok()
        .map(|row| row.saturating_add(1))
}

/// Windows has no job control.
pub fn suspend() {}

pub fn in_background() -> bool {
    false
}

fn mode_of(handle: HANDLE) -> Option<u32> {
    let mut mode = 0;
    // SAFETY: `mode` is a valid out pointer; a non-console handle makes the call fail.
    (unsafe { GetConsoleMode(handle, &mut mode) } != 0).then_some(mode)
}

fn set_mode(handle: HANDLE, mode: u32) {
    // SAFETY: changing the mode of an invalid handle only returns an error.
    unsafe { SetConsoleMode(handle, mode) };
}

/// Console modes, restored on drop.
pub struct Console {
    input: HANDLE,
    output: HANDLE,
    input_mode: Option<u32>,
    output_mode: Option<u32>,
}

impl Console {
    /// Remembers the current modes and turns on ANSI escape codes.
    pub fn new() -> Self {
        // SAFETY: `GetStdHandle` has no preconditions.
        let (input, output) = unsafe {
            (
                GetStdHandle(STD_INPUT_HANDLE),
                GetStdHandle(STD_OUTPUT_HANDLE),
            )
        };
        let console = Self {
            input,
            output,
            input_mode: mode_of(input),
            output_mode: mode_of(output),
        };
        if let Some(mode) = console.output_mode {
            set_mode(
                output,
                mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
            );
        }
        console
    }

    /// Turns off echo, and QuickEdit, so a mouse click cannot freeze the screen.
    pub fn quiet(&self) {
        if let Some(mode) = self.input_mode {
            set_mode(self.input, quiet_input_mode(mode));
        }
    }

    /// Restores echo and discards what was typed meanwhile.
    pub fn restore(&self) {
        if let Some(mode) = self.input_mode {
            // SAFETY: flushes the input buffer of a console handle.
            unsafe { FlushConsoleInputBuffer(self.input) };
            // Without the extended flags bit QuickEdit would stay off.
            set_mode(self.input, mode | ENABLE_EXTENDED_FLAGS);
        }
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        self.restore();
        // Runs after the final escape codes were written.
        if let Some(mode) = self.output_mode {
            set_mode(self.output, mode);
        }
    }
}
