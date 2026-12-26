//! `--log`: one CSV row per sample.

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;

use crate::ui::Reading;

const HEADER: &str = "time,cpu_usage_percent,cpu_temp_c,cpu_memory_mib,cpu_power_w,\
                      gpu_usage_percent,gpu_temp_c,gpu_memory_mib,gpu_power_w";

/// An open log. Each row is one write, so stopping at any moment keeps whole rows.
pub struct Log<W = File> {
    target: W,
    /// The last write failed and may have left half a row.
    broken: bool,
}

impl Log {
    /// Appends to `path`, writing the header into a new file. A file that holds
    /// something else is left alone.
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(path)?;
        let metadata = file.metadata()?;
        // A pipe or a device has nothing to read back.
        if metadata.is_file() && metadata.len() > 0 {
            let mut first = Vec::new();
            BufReader::new(&file)
                .take(HEADER.len() as u64 + 2)
                .read_until(b'\n', &mut first)?;
            if first.trim_ascii_end() != HEADER.as_bytes() {
                return Err(io::Error::other(
                    "the file exists and is not a cgmonitor log",
                ));
            }
        } else {
            file.write_all(format!("{HEADER}\n").as_bytes())?;
        }
        Ok(Self {
            target: file,
            broken: false,
        })
    }
}

impl<W: Write> Log<W> {
    pub fn write(&mut self, time: &str, cpu: Reading, gpu: Reading) -> io::Result<()> {
        // A line end first closes whatever a failed write left behind.
        let start = if self.broken { "\n" } else { "" };
        let row = format!("{start}{time},{},{}\n", fields(cpu), fields(gpu));
        let result = self.target.write_all(row.as_bytes());
        self.broken = result.is_err();
        result
    }
}

/// `2026-12-31 23:59:59`, which spreadsheets read as a date.
pub fn timestamp(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> String {
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

/// Usage, temperature, memory in MiB and power; a missing value stays empty.
fn fields(reading: Reading) -> String {
    let number = |value: Option<f32>, decimals: usize| {
        value.map_or_else(String::new, |value| format!("{value:.decimals$}"))
    };
    let memory = reading
        .memory
        .map_or_else(String::new, |memory| (memory.used >> 20).to_string());
    format!(
        "{},{},{memory},{}",
        number(reading.usage, 1),
        number(reading.temp, 0),
        number(reading.power, 1)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Memory;
    use std::fs;
    use std::path::PathBuf;

    fn reading() -> Reading {
        Reading {
            usage: Some(23.42),
            temp: Some(45.0),
            memory: Some(Memory {
                used: 2048 << 20,
                total: 4096 << 20,
            }),
            power: Some(15.04),
        }
    }

    /// A file that does not exist yet, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("cgmonitor-{}-{test}.csv", std::process::id()));
            let _ = fs::remove_file(&path);
            Self(path)
        }

        fn text(&self) -> String {
            fs::read_to_string(&self.0).unwrap()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn writes_one_header_and_appends() {
        let file = Scratch::new("append");
        for time in ["first", "second"] {
            let mut log = Log::open(&file.0).unwrap();
            log.write(time, reading(), Reading::default()).unwrap();
        }
        assert_eq!(
            file.text(),
            format!("{HEADER}\nfirst,23.4,45,2048,15.0,,,,\nsecond,23.4,45,2048,15.0,,,,\n")
        );
    }

    #[test]
    fn refuses_a_file_that_is_not_a_log() {
        let file = Scratch::new("foreign");
        fs::write(&file.0, "precious notes\n").unwrap();
        assert!(Log::open(&file.0).is_err());
        assert_eq!(file.text(), "precious notes\n");
    }

    #[test]
    fn accepts_a_log_saved_with_windows_line_ends() {
        let file = Scratch::new("crlf");
        fs::write(&file.0, format!("{HEADER}\r\n")).unwrap();
        assert!(Log::open(&file.0).is_ok());
    }

    /// Fails once, after taking half of what it was given.
    #[derive(Default)]
    struct Flaky {
        text: Vec<u8>,
        failed: bool,
    }

    impl Write for Flaky {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            if !self.failed {
                self.failed = true;
                self.text.extend_from_slice(&data[..5]);
                return Err(io::Error::other("disk full"));
            }
            self.text.extend_from_slice(data);
            Ok(data.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_failed_row_does_not_swallow_the_next() {
        let mut log = Log {
            target: Flaky::default(),
            broken: false,
        };
        assert!(log.write("lost!", reading(), reading()).is_err());
        log.write("kept", Reading::default(), Reading::default())
            .unwrap();
        assert_eq!(log.target.text, b"lost!\nkept,,,,,,,,\n");
    }

    #[test]
    fn formats_the_time_with_leading_zeros() {
        assert_eq!(timestamp(2026, 1, 2, 3, 4, 5), "2026-01-02 03:04:05");
    }
}
