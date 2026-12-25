//! Terminal modes and the signals that affect them.

use std::io;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use signal_hook::consts::{SIGCONT, SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGTSTP, SIGWINCH};
use signal_hook::iterator::Signals;

/// Hides the cursor and turns line wrapping off, so narrow terminals cut rows instead.
pub const ENTER: &str = "\x1b[?25l\x1b[?7l";
/// Clears the screen: after a resize the old table may have been re-wrapped.
pub const CLEAR: &str = "\x1b[H\x1b[2J";
/// Undoes `ENTER`.
pub const LEAVE: &str = "\x1b[?7h\x1b[?25h";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Stop,
    Suspend,
    Resume,
    Resize,
}

/// Forwards process signals as events through a channel.
pub fn events() -> io::Result<Receiver<Event>> {
    let mut signals = Signals::new([SIGINT, SIGTERM, SIGHUP, SIGQUIT, SIGTSTP, SIGCONT, SIGWINCH])?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for signal in signals.forever() {
            let event = match signal {
                SIGTSTP => Event::Suspend,
                SIGCONT => Event::Resume,
                SIGWINCH => Event::Resize,
                _ => Event::Stop,
            };
            if sender.send(event).is_err() {
                break;
            }
        }
    });
    Ok(receiver)
}

/// Stops the process, as the default Ctrl+Z action would.
pub fn suspend() {
    let _ = signal_hook::low_level::raise(signal_hook::consts::SIGSTOP);
}

/// Whether `fd` is our terminal and another process group owns it.
fn owned_by_others(fd: libc::c_int) -> bool {
    // SAFETY: both calls only read process state; a non-terminal gives -1.
    let foreground = unsafe { libc::tcgetpgrp(fd) };
    foreground != -1 && foreground != unsafe { libc::getpgrp() }
}

/// Whether drawing now would overwrite whatever runs in the foreground.
pub fn in_background() -> bool {
    owned_by_others(libc::STDOUT_FILENO)
}

/// Keyboard echo of the terminal on stdin, restored on drop.
pub struct Echo {
    original: Option<libc::termios>,
}

impl Echo {
    pub fn new() -> Self {
        // SAFETY: `termios` is plain data, filled in by `tcgetattr` before use.
        let mut mode: libc::termios = unsafe { std::mem::zeroed() };
        let is_terminal = unsafe { libc::tcgetattr(libc::STDIN_FILENO, &mut mode) } == 0;
        Self {
            original: is_terminal.then_some(mode),
        }
    }

    /// Turns echo off. Safe to repeat; does nothing in the background.
    pub fn disable(&self) {
        if let Some(mut mode) = self.original {
            mode.c_lflag &= !(libc::ECHO | libc::ECHONL);
            apply(&mode);
        }
    }

    /// Restores the original mode and discards what was typed meanwhile.
    pub fn restore(&self) {
        if let Some(mode) = self.original
            && apply(&mode)
        {
            // SAFETY: flushes the input queue of a valid descriptor.
            unsafe { libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH) };
        }
    }
}

impl Drop for Echo {
    fn drop(&mut self) {
        self.restore();
    }
}

fn apply(mode: &libc::termios) -> bool {
    // Changing modes from the background would stop the process (SIGTTOU).
    // SAFETY: `mode` is a valid `termios` obtained from `tcgetattr`.
    !owned_by_others(libc::STDIN_FILENO)
        && unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, mode) } == 0
}
