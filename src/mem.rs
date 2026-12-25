//! System memory from `/proc/meminfo`.

use std::fs;

use crate::ui::Memory;

const MEMINFO_PATH: &str = "/proc/meminfo";

/// Used memory excludes what the kernel can reclaim (`MemAvailable`).
pub fn parse_meminfo(meminfo: &str) -> Option<Memory> {
    let field = |name: &str| -> Option<u64> {
        let line = meminfo.lines().find_map(|line| line.strip_prefix(name))?;
        let kib: u64 = line.split_whitespace().next()?.parse().ok()?;
        kib.checked_mul(1024)
    };
    let total = field("MemTotal:")?;
    let available = field("MemAvailable:")?;
    Some(Memory {
        used: total.saturating_sub(available),
        total,
    })
}

pub fn sample() -> Option<Memory> {
    parse_meminfo(&fs::read_to_string(MEMINFO_PATH).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_is_total_minus_available() {
        let text = "MemTotal:       16000 kB\nMemFree:  1000 kB\nMemAvailable:   12000 kB\n";
        assert_eq!(
            parse_meminfo(text),
            Some(Memory {
                used: 4000 * 1024,
                total: 16000 * 1024
            })
        );
    }

    #[test]
    fn missing_or_bad_fields_give_none() {
        for text in [
            "",
            "MemTotal: 16000 kB\n",
            "MemAvailable: 12000 kB\n",
            "MemTotal: x kB\nMemAvailable: 12000 kB\n",
        ] {
            assert_eq!(parse_meminfo(text), None, "{text:?}");
        }
    }

    #[test]
    fn available_above_total_does_not_underflow() {
        let memory = parse_meminfo("MemTotal: 10 kB\nMemAvailable: 20 kB\n");
        assert_eq!(memory.map(|memory| memory.used), Some(0));
    }
}
