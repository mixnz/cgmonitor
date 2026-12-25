mod cpu;
mod gpu;
mod ui;

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use cpu::CpuSampler;
use gpu::Gpu;

const DEFAULT_INTERVAL: Duration = Duration::from_secs(1);
const MIN_INTERVAL: Duration = Duration::from_millis(100);
/// Upper bound of the first wait, so CPU usage appears quickly.
const WARMUP: Duration = Duration::from_millis(200);
const HIDE_CURSOR: &str = "\x1b[?25l";
const SHOW_CURSOR: &str = "\x1b[?25h";
/// Moves back to the first of the three rendered lines.
const CURSOR_TO_TOP: &str = "\x1b[3A\r";

/// Parses the arguments after the program name; `None` means invalid.
fn parse_args(mut args: impl Iterator<Item = String>) -> Option<Duration> {
    let mut interval = DEFAULT_INTERVAL;
    while let Some(arg) = args.next() {
        if arg != "-n" {
            return None;
        }
        let seconds: f64 = args.next()?.parse().ok()?;
        interval = Duration::try_from_secs_f64(seconds).ok()?;
        if interval < MIN_INTERVAL {
            return None;
        }
    }
    Some(interval)
}

/// Redraws until a signal arrives or stdout can no longer be written.
fn run(interval: Duration, stop: &Receiver<()>, out: &mut impl Write) -> io::Result<()> {
    let mut cpu = CpuSampler::new();
    let gpu = Gpu::new();
    let mut wait = interval.min(WARMUP);
    let mut prefix = HIDE_CURSOR;
    loop {
        let screen = ui::render(cpu.sample(), gpu.sample());
        write!(out, "{prefix}{screen}")?;
        out.flush()?;
        if stop.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) {
            return Ok(());
        }
        wait = interval;
        prefix = CURSOR_TO_TOP;
    }
}

fn main() -> ExitCode {
    let Some(interval) = parse_args(std::env::args().skip(1)) else {
        eprintln!("Usage: cgmonitor [-n seconds]  (default 1, minimum 0.1)");
        return ExitCode::from(2);
    };
    let (sender, stop) = mpsc::channel();
    let handler = ctrlc::set_handler(move || {
        let _ = sender.send(());
    });
    if let Err(error) = handler {
        eprintln!("cgmonitor: cannot install signal handler: {error}");
        return ExitCode::FAILURE;
    }
    let mut out = io::stdout().lock();
    // A write error means the terminal or pipe is gone: exit quietly.
    let _ = run(interval, &stop, &mut out);
    let _ = write!(out, "{SHOW_CURSOR}");
    let _ = out.flush();
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Duration> {
        parse_args(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn accepts_default_and_decimal_intervals() {
        assert_eq!(parse(&[]), Some(Duration::from_secs(1)));
        assert_eq!(parse(&["-n", "0.5"]), Some(Duration::from_millis(500)));
        assert_eq!(parse(&["-n", "0.1"]), Some(Duration::from_millis(100)));
        assert_eq!(parse(&["-n", "10"]), Some(Duration::from_secs(10)));
    }

    #[test]
    fn rejects_invalid_arguments() {
        let cases: &[&[&str]] = &[
            &["-n", "0"],
            &["-n", "0.09"],
            &["-n", "-1"],
            &["-n", "abc"],
            &["-n", "inf"],
            &["-n", "nan"],
            &["-n", "1e300"],
            &["-n"],
            &["-x"],
            &["-n", "1", "extra"],
        ];
        for args in cases {
            assert_eq!(parse(args), None, "{args:?}");
        }
    }
}
