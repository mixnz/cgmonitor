//! Ranking of processes, shared by all platforms.

use std::collections::HashMap;

/// Longest list shown.
pub const TOP: usize = 5;

/// One running process as the system reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub pid: u32,
    /// Start time, which tells apart two processes that got the same PID.
    pub start: u64,
    pub name: String,
    /// Cumulative CPU time, in the unit of the system total.
    pub time: u64,
    /// Resident memory in bytes.
    pub memory: u64,
}

/// GPU use of one process.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuUse {
    pub pid: u32,
    pub usage: Option<f32>,
    pub memory: Option<u64>,
}

/// One line of a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub pid: u32,
    pub name: String,
    pub usage: Option<f32>,
    pub memory: Option<u64>,
}

/// Both lists; `None` means the list cannot be read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lists {
    pub cpu: Option<Vec<Row>>,
    pub gpu: Option<Vec<Row>>,
}

/// Keeps the previous CPU times between samples.
#[derive(Default)]
pub struct Tracker {
    previous: HashMap<(u32, u64), u64>,
    total: Option<u64>,
}

impl Tracker {
    /// The busiest processes since the last call; `total` is the CPU time of all cores.
    pub fn cpu_rows(&mut self, processes: &[Proc], total: u64) -> Vec<Row> {
        let elapsed = self.total.map(|previous| total.saturating_sub(previous));
        let mut used: Vec<(f32, &Proc)> = Vec::new();
        if let Some(elapsed) = elapsed.filter(|&elapsed| elapsed > 0) {
            for process in processes {
                if let Some(&before) = self.previous.get(&(process.pid, process.start)) {
                    let busy = process.time.saturating_sub(before);
                    let percent = (100.0 * busy as f32 / elapsed as f32).min(100.0);
                    used.push((percent, process));
                }
            }
        }
        self.previous = processes
            .iter()
            .map(|process| ((process.pid, process.start), process.time))
            .collect();
        self.total = Some(total);
        used.sort_by(|(a, x), (b, y)| {
            b.total_cmp(a)
                .then(y.memory.cmp(&x.memory))
                .then(x.pid.cmp(&y.pid))
        });
        used.into_iter()
            .take(TOP)
            .map(|(percent, process)| Row {
                pid: process.pid,
                name: process.name.clone(),
                usage: Some(percent),
                memory: Some(process.memory),
            })
            .collect()
    }
}

/// The busiest GPU processes, named from the process snapshot.
pub fn gpu_rows(uses: &[GpuUse], processes: &[Proc]) -> Vec<Row> {
    let mut ranked = uses.to_vec();
    ranked.sort_by(|a, b| {
        b.usage
            .unwrap_or(-1.0)
            .total_cmp(&a.usage.unwrap_or(-1.0))
            .then(b.memory.cmp(&a.memory))
            .then(a.pid.cmp(&b.pid))
    });
    ranked
        .into_iter()
        .take(TOP)
        .map(|used| Row {
            pid: used.pid,
            name: processes
                .iter()
                .find(|process| process.pid == used.pid)
                .map_or_else(|| "?".to_string(), |process| process.name.clone()),
            usage: used.usage,
            memory: used.memory,
        })
        .collect()
}

/// Rows per list that fit a window of `height` lines; `None` or 0 means unknown.
/// `extra` counts the other lines under the table: peaks and hint.
pub fn list_length(height: Option<u16>, extra: usize) -> usize {
    // Table, blank lines, list headers and the line the cursor ends on.
    const OTHER_LINES: usize = 3 + 2 + 2 + 1;
    let Some(height) = height.filter(|&height| height > 0) else {
        return TOP;
    };
    let free = usize::from(height).saturating_sub(OTHER_LINES + extra);
    (free / 2).min(TOP)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, start: u64, time: u64, memory: u64) -> Proc {
        Proc {
            pid,
            start,
            name: format!("p{pid}"),
            time,
            memory,
        }
    }

    fn pids(rows: &[Row]) -> Vec<u32> {
        rows.iter().map(|row| row.pid).collect()
    }

    #[test]
    fn first_sample_has_no_rows() {
        let mut tracker = Tracker::default();
        assert_eq!(tracker.cpu_rows(&[process(1, 0, 50, 0)], 1000), []);
    }

    #[test]
    fn ranks_by_share_of_the_whole_machine() {
        let mut tracker = Tracker::default();
        let before: Vec<Proc> = (1..=7).map(|pid| process(pid, 0, 100, 0)).collect();
        tracker.cpu_rows(&before, 1000);
        let after: Vec<Proc> = (1..=7)
            .map(|pid| process(pid, 0, 100 + u64::from(pid) * 10, 0))
            .collect();
        let rows = tracker.cpu_rows(&after, 2000);
        assert_eq!(pids(&rows), [7, 6, 5, 4, 3]);
        assert_eq!(rows[0].usage, Some(7.0));
        assert_eq!(rows[0].name, "p7");
    }

    #[test]
    fn equal_usage_is_ordered_by_memory() {
        let mut tracker = Tracker::default();
        let processes = [process(1, 0, 5, 10), process(2, 0, 5, 30)];
        tracker.cpu_rows(&processes, 100);
        assert_eq!(pids(&tracker.cpu_rows(&processes, 200)), [2, 1]);
    }

    #[test]
    fn a_reused_pid_is_a_new_process() {
        let mut tracker = Tracker::default();
        tracker.cpu_rows(&[process(1, 0, 900, 0)], 1000);
        assert_eq!(tracker.cpu_rows(&[process(1, 8, 950, 0)], 2000), []);
    }

    #[test]
    fn usage_never_exceeds_the_whole_machine() {
        let mut tracker = Tracker::default();
        tracker.cpu_rows(&[process(1, 0, 0, 0)], 100);
        // The total was read slightly before the process times.
        let rows = tracker.cpu_rows(&[process(1, 0, 30, 0)], 120);
        assert_eq!(rows[0].usage, Some(100.0));
        assert_eq!(tracker.cpu_rows(&[process(1, 0, 30, 0)], 120), []);
    }

    #[test]
    fn gpu_rows_are_ranked_and_named() {
        let uses = [
            GpuUse {
                pid: 1,
                usage: Some(0.0),
                memory: Some(500),
            },
            GpuUse {
                pid: 2,
                usage: Some(90.0),
                memory: Some(100),
            },
            GpuUse {
                pid: 3,
                usage: None,
                memory: Some(900),
            },
        ];
        let rows = gpu_rows(&uses, &[process(2, 0, 0, 0), process(1, 0, 0, 0)]);
        assert_eq!(pids(&rows), [2, 1, 3]);
        assert_eq!(rows[0].name, "p2");
        assert_eq!(rows[2].name, "?");
    }

    #[test]
    fn list_length_follows_the_window_height() {
        // 3 table lines, 2 blank lines, 2 headers and the cursor line are not rows.
        for (height, extra, length) in [
            (None, 0, 5),
            (Some(0), 0, 5),
            (Some(50), 0, 5),
            (Some(18), 0, 5),
            (Some(17), 0, 4),
            (Some(18), 1, 4),
            (Some(20), 3, 4),
            (Some(10), 0, 1),
            (Some(9), 0, 0),
            (Some(2), 1, 0),
        ] {
            assert_eq!(list_length(height, extra), length, "{height:?} {extra}");
        }
    }
}
