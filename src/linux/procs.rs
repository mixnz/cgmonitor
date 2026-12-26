//! Processes from `/proc/<pid>/stat`, GPU use through NVML.

use std::fs;

use crate::gpu::Gpu;
use crate::procs::{Lists, Proc, Tracker, gpu_rows};

const STAT_PATH: &str = "/proc/stat";

/// Parses one `/proc/<pid>/stat` line.
fn parse_process(stat: &str, page_size: u64) -> Option<Proc> {
    // The name sits in parentheses and may itself contain them or spaces.
    let (head, tail) = stat.rsplit_once(')')?;
    let (pid, name) = head.split_once(" (")?;
    // `tail` starts at field 3 (state) of proc(5).
    let fields: Vec<&str> = tail.split_whitespace().collect();
    let number = |field: usize| -> Option<u64> { fields.get(field - 3)?.parse().ok() };
    Some(Proc {
        pid: pid.parse().ok()?,
        start: number(22)?,
        name: name.to_string(),
        time: number(14)?.saturating_add(number(15)?),
        memory: number(24)?.saturating_mul(page_size),
    })
}

/// Every readable process; one that exits meanwhile is skipped.
fn snapshot(page_size: u64) -> Option<Vec<Proc>> {
    let processes = fs::read_dir("/proc")
        .ok()?
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            name.as_encoded_bytes().iter().all(u8::is_ascii_digit)
        })
        .filter_map(|entry| {
            // A process name is not always UTF-8.
            let stat = fs::read(entry.path().join("stat")).ok()?;
            parse_process(&String::from_utf8_lossy(&stat), page_size)
        })
        .collect();
    Some(processes)
}

fn total_time() -> Option<u64> {
    let stat = fs::read_to_string(STAT_PATH).ok()?;
    Some(super::cpu::parse_times(&stat)?.total())
}

/// Keeps the previous CPU times between samples.
pub struct ProcessSampler {
    tracker: Tracker,
    page_size: u64,
}

impl ProcessSampler {
    pub fn new() -> Self {
        // SAFETY: `sysconf` has no preconditions.
        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        Self {
            tracker: Tracker::default(),
            page_size: u64::try_from(page_size).unwrap_or(4096),
        }
    }

    pub fn sample(&mut self, gpu: &Gpu) -> Lists {
        let processes = snapshot(self.page_size);
        let cpu = processes
            .as_deref()
            .zip(total_time())
            .map(|(processes, total)| self.tracker.cpu_rows(processes, total));
        let gpu = gpu
            .processes()
            .map(|uses| gpu_rows(&uses, processes.as_deref().unwrap_or_default()));
        Lists { cpu, gpu }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AFTER_NAME: &str =
        "S 1 1 1 0 -1 4194304 10 0 0 0 250 50 7 7 20 0 4 0 9876 123456 300 1844";

    #[test]
    fn reads_times_start_and_memory() {
        let process = parse_process(&format!("42 (python) {AFTER_NAME}\n"), 4096);
        assert_eq!(
            process,
            Some(Proc {
                pid: 42,
                start: 9876,
                name: "python".to_string(),
                time: 300,
                memory: 300 * 4096,
            })
        );
    }

    #[test]
    fn name_may_contain_spaces_and_parentheses() {
        let process = parse_process(&format!("7 (a) (b c) {AFTER_NAME}"), 4096);
        assert_eq!(process.map(|process| process.name), Some("a) (b c".into()));
    }

    #[test]
    fn malformed_lines_give_none() {
        for stat in ["", "42 python S 1", "42 (python) S 1 2", "x (python) S"] {
            assert_eq!(parse_process(stat, 4096), None, "{stat:?}");
        }
    }

    #[test]
    fn snapshot_contains_this_process() {
        let processes = snapshot(4096).expect("/proc");
        assert!(processes.iter().any(|p| p.pid == std::process::id()));
    }
}
