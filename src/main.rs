mod cpu;
#[cfg(any(windows, test))]
mod cpu_temp;
mod gpu;
mod log;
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

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use gpu::Gpu;
use log::Log;
use platform::cpu::CpuSampler;
use platform::procs::ProcessSampler;
use platform::term::{Console, events, height, in_background, suspend};
use procs::Lists;
use term::Event;
use ui::{Peaks, Reading, Screen};

const USAGE: &str = "\
Usage: cgmonitor [-n seconds] [--top] [--peak] [--log file]
       cgmonitor update

  -n seconds     refresh interval (default 1, minimum 0.1)
  --top          also list the busiest CPU and GPU processes
  --peak         also show the highest temperature and power since start
  --log file     also append every sample to a CSV file
  update         install the latest release over this one
  -h, --help     show this help
  -V, --version  show the version

Temperatures turn yellow from 75 °C and red from 85 °C; set NO_COLOR to stop that.
";

const DEFAULT_INTERVAL: Duration = Duration::from_secs(1);
const MIN_INTERVAL: Duration = Duration::from_millis(100);
/// Upper bound of the first wait, so CPU usage appears quickly.
const WARMUP: Duration = Duration::from_millis(200);
/// How long to wait for the `SIGCONT` that follows a suspension.
const RESUME_GRACE: Duration = Duration::from_millis(100);

/// What the table shows and how often.
#[derive(Debug, PartialEq)]
struct Options {
    interval: Duration,
    /// Also the process lists.
    top: bool,
    /// Also the highest temperature and power.
    peak: bool,
    /// CSV file that gets every sample.
    log: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
enum Action {
    /// Show the table.
    Monitor(Options),
    Update,
    Help,
    Version,
}

/// Parses the arguments after the program name; `None` means invalid.
fn parse_args(args: impl Iterator<Item = OsString>) -> Option<Action> {
    let mut args = args.peekable();
    // Commands that stand alone.
    let command = match args.peek().and_then(|arg| arg.to_str()) {
        Some("update" | "upgrade") => Some(Action::Update),
        Some("-h" | "--help") => Some(Action::Help),
        Some("-V" | "--version") => Some(Action::Version),
        _ => None,
    };
    if command.is_some() {
        args.next();
        return command.filter(|_| args.next().is_none());
    }
    let mut options = Options {
        interval: DEFAULT_INTERVAL,
        top: false,
        peak: false,
        log: None,
    };
    while let Some(arg) = args.next() {
        match arg.to_str()? {
            "--top" => {
                options.top = true;
                continue;
            }
            "--peak" => {
                options.peak = true;
                continue;
            }
            "--log" => {
                // A forgotten name must not create a file called `--top`.
                let path = args
                    .next()
                    .filter(|path| !path.as_encoded_bytes().starts_with(b"-"))?;
                options.log = Some(path.into());
                continue;
            }
            "-n" => {}
            _ => return None,
        }
        let seconds: f64 = args.next()?.to_str()?.parse().ok()?;
        options.interval = Duration::try_from_secs_f64(seconds).ok()?;
        if options.interval < MIN_INTERVAL {
            return None;
        }
    }
    Some(Action::Monitor(options))
}

/// The values of one sample.
struct Sample {
    cpu: Reading,
    gpu: Reading,
    lists: Option<Lists>,
}

/// The screen for one sample, fitted to the window as it is now.
fn draw(sample: &Sample, peaks: Option<&Peaks>, hint: Option<&str>, color: bool) -> String {
    let extra = peaks.map_or(0, |_| Peaks::LINES) + usize::from(hint.is_some());
    let lists = sample.lists.as_ref();
    ui::render(&Screen {
        cpu: sample.cpu,
        gpu: sample.gpu,
        peaks,
        lists,
        length: lists.map_or(0, |_| procs::list_length(height(), extra)),
        hint,
        color,
    })
}

/// Moves back to the first line of a screen that was just drawn.
fn to_top(screen: &str) -> String {
    format!("\x1b[{}A\r", screen.lines().count())
}

/// Redraws until asked to stop or stdout can no longer be written.
fn run(
    options: &Options,
    mut log: Option<Log>,
    signals: &Receiver<Event>,
    console: &Console,
    out: &mut impl Write,
) -> io::Result<()> {
    let mut cpu = CpuSampler::new();
    let gpu = Gpu::new();
    // Without `--top` no process is ever read.
    let mut processes = options.top.then(ProcessSampler::new);
    let mut peaks = Peaks::default();
    // https://no-color.org: any non-empty value turns colours off.
    let color = std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
    let mut wait = options.interval.min(WARMUP);
    // The first sample has no CPU usage yet, so it is not logged.
    let mut first = true;
    let mut log_failed = false;
    // `ENTER` draws a new table where the cursor is; moving up redraws it in place.
    let mut prefix = term::ENTER.to_string();
    loop {
        let sample = Sample {
            cpu: cpu.sample(),
            gpu: gpu.sample(),
            lists: processes.as_mut().map(|sampler| sampler.sample(&gpu)),
        };
        peaks.update(sample.cpu, sample.gpu);
        if let Some(log) = log.as_mut().filter(|_| !first) {
            let time = platform::local_time();
            log_failed = log.write(&time, sample.cpu, sample.gpu).is_err();
        }
        first = false;
        let hint = if log_failed {
            Some("cannot write the log, still trying")
        } else {
            cpu.hint()
        };
        let shown = options.peak.then_some(&peaks);
        let mut screen = draw(&sample, shown, hint, color);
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
                    screen = draw(&sample, shown, hint, color);
                    write!(out, "{}{}{screen}", term::CLEAR, term::ENTER)?;
                    out.flush()?;
                    prefix = to_top(&screen);
                }
                Ok(Event::Resize) => {}
                other => break other,
            }
        };
        match event {
            Err(RecvTimeoutError::Timeout) => wait = options.interval,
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
    let options = match parse_args(std::env::args_os().skip(1)) {
        Some(Action::Monitor(options)) => options,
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
    // Opened before anything is drawn, so a wrong path is reported plainly.
    let log = match options.log.as_deref().map(Log::open).transpose() {
        Ok(log) => log,
        Err(error) => {
            let path = options.log.unwrap_or_default();
            eprintln!("cgmonitor: cannot log to {}: {error}", path.display());
            return ExitCode::FAILURE;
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
    let _ = run(&options, log, &signals, &console, &mut out);
    let _ = write!(out, "{}", term::LEAVE);
    let _ = out.flush();
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(args: &[&str]) -> Option<Action> {
        parse_args(args.iter().map(OsString::from))
    }

    fn parse(args: &[&str]) -> Option<Duration> {
        match action(args)? {
            Action::Monitor(options) => Some(options.interval),
            _ => None,
        }
    }

    #[test]
    fn log_takes_a_file_name() {
        let log = |args: &[&str]| match action(args) {
            Some(Action::Monitor(options)) => options.log,
            _ => None,
        };
        assert_eq!(log(&["--log", "a.csv", "--top"]), Some("a.csv".into()));
        for args in [&["--log"][..], &["--log", "--top"], &["--log", "-n"]] {
            assert_eq!(action(args), None, "{args:?}");
        }
    }

    #[test]
    fn peaks_are_off_unless_asked_for() {
        let peak = |args: &[&str]| match action(args) {
            Some(Action::Monitor(options)) => options.peak,
            other => panic!("{other:?}"),
        };
        assert!(!peak(&["--top"]));
        assert!(peak(&["--peak"]));
        assert!(peak(&["-n", "2", "--peak", "--top"]));
    }

    #[test]
    fn process_lists_are_off_unless_asked_for() {
        let monitor = |seconds, top| {
            Some(Action::Monitor(Options {
                interval: Duration::from_secs(seconds),
                top,
                peak: false,
                log: None,
            }))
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
        for word in [
            "-n",
            "--top",
            "--peak",
            "--log",
            "update",
            "--help",
            "--version",
        ] {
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
