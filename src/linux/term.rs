//! Terminal modes and the signals that affect them.

use std::io;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use signal_hook::consts::{SIGCONT, SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGTSTP, SIGWINCH};
use signal_hook::iterator::Signals;

use crate::term::Event;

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

/// Lines in the terminal; `None` when stdout is not one.
pub fn height() -> Option<u16> {
    // SAFETY: `winsize` is plain data, filled in by the call.
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) } == 0;
    ok.then_some(size.ws_row)
}

/// Terminal mode of stdin (keyboard echo, flow control), restored on drop.
pub struct Console {
    original: Option<libc::termios>,
}

impl Console {
    pub fn new() -> Self {
        // SAFETY: `termios` is plain data, filled in by `tcgetattr` before use.
        let mut mode: libc::termios = unsafe { std::mem::zeroed() };
        let is_terminal = unsafe { libc::tcgetattr(libc::STDIN_FILENO, &mut mode) } == 0;
        Self {
            original: is_terminal.then_some(mode),
        }
    }

    /// Turns off echo, and Ctrl+S flow control, which would freeze the screen.
    /// Safe to repeat; does nothing in the background.
    pub fn quiet(&self) {
        if let Some(mut mode) = self.original {
            mode.c_lflag &= !(libc::ECHO | libc::ECHONL);
            mode.c_iflag &= !libc::IXON;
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

impl Drop for Console {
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
