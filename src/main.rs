mod cpu;
#[cfg(any(windows, test))]
mod cpu_temp;
mod gpu;
mod procs;
mod term;
mod ui;
mod update;
#[cfg(any(windows, test))]
mod win_procs;

#[cfg(unix)]
mod linux;
#[cfg(unix)]
use linux as platform;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use gpu::Gpu;
use platform::cpu::CpuSampler;
use platform::procs::ProcessSampler;
use platform::term::{Console, events, height, in_background, suspend};
use procs::Lists;
use term::Event;
use ui::Reading;

const USAGE: &str = "\
Usage: cgmonitor [-n seconds] [--top]
       cgmonitor update

  -n seconds     refresh interval (default 1, minimum 0.1)
  --top          also list the busiest CPU and GPU processes
  update         install the latest release over this one
  -h, --help     show this help
  -V, --version  show the version
";

const DEFAULT_INTERVAL: Duration = Duration::from_secs(1);
const MIN_INTERVAL: Duration = Duration::from_millis(100);
/// Upper bound of the first wait, so CPU usage appears quickly.
const WARMUP: Duration = Duration::from_millis(200);
/// How long to wait for the `SIGCONT` that follows a suspension.
const RESUME_GRACE: Duration = Duration::from_millis(100);

#[derive(Debug, PartialEq)]
enum Action {
    /// Show the table, refreshed at this interval, with the process lists if `top`.
    Monitor {
        interval: Duration,
        top: bool,
    },
    Update,
    Help,
    Version,
}

/// Parses the arguments after the program name; `None` means invalid.
fn parse_args(args: impl Iterator<Item = String>) -> Option<Action> {
    let mut args = args.peekable();
    // Commands that stand alone.
    let command = match args.peek().map(String::as_str) {
        Some("update" | "upgrade") => Some(Action::Update),
        Some("-h" | "--help") => Some(Action::Help),
        Some("-V" | "--version") => Some(Action::Version),
        _ => None,
    };
    if command.is_some() {
        args.next();
        return command.filter(|_| args.next().is_none());
    }
    let mut interval = DEFAULT_INTERVAL;
    let mut top = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--top" => {
                top = true;
                continue;
            }
            "-n" => {}
            _ => return None,
        }
        let seconds: f64 = args.next()?.parse().ok()?;
        interval = Duration::try_from_secs_f64(seconds).ok()?;
        if interval < MIN_INTERVAL {
            return None;
        }
    }
    Some(Action::Monitor { interval, top })
}

/// The screen for one sample, fitted to the window as it is now.
fn draw(cpu: Reading, gpu: Reading, lists: Option<&Lists>, hint: Option<&str>) -> String {
    let length = lists.map_or(0, |_| procs::list_length(height(), hint.is_some()));
    let lists = lists.unwrap_or(&Lists {
        cpu: None,
        gpu: None,
    });
    ui::render(cpu, gpu, lists, length, hint)
}

/// Moves back to the first line of a screen that was just drawn.
fn to_top(screen: &str) -> String {
    format!("\x1b[{}A\r", screen.lines().count())
}

/// Redraws until asked to stop or stdout can no longer be written.
fn run(
    interval: Duration,
    top: bool,
    signals: &Receiver<Event>,
    console: &Console,
    out: &mut impl Write,
) -> io::Result<()> {
    let mut cpu = CpuSampler::new();
    let gpu = Gpu::new();
    // Without `--top` no process is ever read.
    let mut processes = top.then(ProcessSampler::new);
    let mut wait = interval.min(WARMUP);
    // `ENTER` draws a new table where the cursor is; moving up redraws it in place.
    let mut prefix = term::ENTER.to_string();
    loop {
        let readings = (cpu.sample(), gpu.sample());
        let lists = processes.as_mut().map(|sampler| sampler.sample(&gpu));
        let mut screen = draw(readings.0, readings.1, lists.as_ref(), cpu.hint());
        if in_background() {
            prefix = term::ENTER.to_string();
        } else {
            console.quiet();
            write!(out, "{prefix}{screen}{}", term::CLEAR_BELOW)?;
            out.flush()?;
            prefix = to_top(&screen);
        }
        // A resize only repaints the last sample; the sampling period is unchanged.
        let started = Instant::now();
        let event = loop {
            match signals.recv_timeout(wait.saturating_sub(started.elapsed())) {
                Ok(Event::Resize) if !in_background() => {
                    screen = draw(readings.0, readings.1, lists.as_ref(), cpu.hint());
                    write!(out, "{}{}{screen}", term::CLEAR, term::ENTER)?;
                    out.flush()?;
                    prefix = to_top(&screen);
                }
                Ok(Event::Resize) => {}
                other => break other,
            }
        };
        match event {
            Err(RecvTimeoutError::Timeout) => wait = interval,
            Ok(Event::Resume) => prefix = term::ENTER.to_string(),
            Ok(Event::Suspend) => {
                write!(out, "{}", term::LEAVE)?;
                out.flush()?;
                console.restore();
                suspend();
                // Consume the matching resume, so the table is not drawn twice.
                loop {
                    match signals.recv_timeout(RESUME_GRACE) {
                        Ok(Event::Stop) => return Ok(()),
                        Ok(Event::Suspend | Event::Resize) => {}
                        Ok(Event::Resume) | Err(_) => break,
                    }
                }
                prefix = term::ENTER.to_string();
            }
            // Handled while waiting above.
            Ok(Event::Resize) => {}
            Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn print(text: &str) -> ExitCode {
    let _ = io::stdout().write_all(text.as_bytes());
    ExitCode::SUCCESS
}

fn update() -> ExitCode {
    match update::update() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cgmonitor: {error}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    update::clean_up();
    let (interval, top) = match parse_args(std::env::args().skip(1)) {
        Some(Action::Monitor { interval, top }) => (interval, top),
        Some(Action::Update) => return update(),
        // `print!` would panic if the reader is gone, as in `cgmonitor --help | head -1`.
        Some(Action::Help) => return print(USAGE),
        Some(Action::Version) => {
            return print(concat!("cgmonitor ", env!("CARGO_PKG_VERSION"), "\n"));
        }
        None => {
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    // Runs before the signal handlers, so Ctrl+C still ends a pending question.
    platform::setup();
    let signals = match events() {
        Ok(signals) => signals,
        Err(error) => {
            eprintln!("cgmonitor: cannot install signal handler: {error}");
            return ExitCode::FAILURE;
        }
    };
    let console = Console::new();
    let mut out = io::stdout().lock();
    // A write error means the terminal or pipe is gone: exit quietly.
    let _ = run(interval, top, &signals, &console, &mut out);
    let _ = write!(out, "{}", term::LEAVE);
    let _ = out.flush();
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(args: &[&str]) -> Option<Action> {
        parse_args(args.iter().map(|arg| arg.to_string()))
    }

    fn parse(args: &[&str]) -> Option<Duration> {
        match action(args)? {
            Action::Monitor { interval, .. } => Some(interval),
            _ => None,
        }
    }

    #[test]
    fn process_lists_are_off_unless_asked_for() {
        let monitor = |seconds, top| {
            Some(Action::Monitor {
                interval: Duration::from_secs(seconds),
                top,
            })
        };
        assert_eq!(action(&[]), monitor(1, false));
        assert_eq!(action(&["--top"]), monitor(1, true));
        assert_eq!(action(&["--top", "-n", "2"]), monitor(2, true));
        assert_eq!(action(&["-n", "2", "--top"]), monitor(2, true));
    }

    #[test]
    fn accepts_default_and_decimal_intervals() {
        assert_eq!(parse(&[]), Some(Duration::from_secs(1)));
        assert_eq!(parse(&["-n", "0.5"]), Some(Duration::from_millis(500)));
        assert_eq!(parse(&["-n", "0.1"]), Some(Duration::from_millis(100)));
        assert_eq!(parse(&["-n", "10"]), Some(Duration::from_secs(10)));
    }

    #[test]
    fn accepts_update_and_upgrade_alone() {
        assert_eq!(action(&["update"]), Some(Action::Update));
        assert_eq!(action(&["upgrade"]), Some(Action::Update));
        assert_eq!(action(&["update", "now"]), None);
        assert_eq!(action(&["-n", "1", "update"]), None);
    }

    #[test]
    fn accepts_help_and_version_alone() {
        for flag in ["--help", "-h"] {
            assert_eq!(action(&[flag]), Some(Action::Help), "{flag}");
        }
        for flag in ["--version", "-V"] {
            assert_eq!(action(&[flag]), Some(Action::Version), "{flag}");
        }
        assert_eq!(action(&["--version", "--top"]), None);
        assert_eq!(action(&["--top", "--help"]), None);
    }

    #[test]
    fn help_names_every_argument() {
        for word in ["-n", "--top", "update", "--help", "--version"] {
            assert!(USAGE.contains(word), "{word}");
        }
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
