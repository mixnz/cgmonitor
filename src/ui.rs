//! Screen layout.

/// Used and total memory in bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Memory {
    pub used: u64,
    pub total: u64,
}

/// One row of values; `None` renders as `N/A`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    /// Usage in percent.
    pub usage: Option<f32>,
    /// Temperature in degrees Celsius.
    pub temp: Option<f32>,
    /// RAM on the CPU row, VRAM on the GPU row.
    pub memory: Option<Memory>,
    /// Power draw in watts.
    pub power: Option<f32>,
}

/// The table, plus the hint line if there is one; each ending in clear-to-end-of-line.
pub fn render(cpu: Reading, gpu: Reading, hint: Option<&str>) -> String {
    let mut screen = format!(
        "      Usage    Temp{:>18}{:>8}\x1b[K\n{}{}",
        "Memory",
        "Power",
        row("CPU", cpu),
        row("GPU", gpu)
    );
    if let Some(hint) = hint {
        screen.push_str(&format!("{hint}\x1b[K\n"));
    }
    screen
}

fn row(name: &str, reading: Reading) -> String {
    format!(
        "{name}{:>8}{:>8}{:>18}{:>8}\x1b[K\n",
        cell(reading.usage, "%"),
        cell(reading.temp, "°C"),
        memory_cell(reading.memory),
        cell(reading.power, "W")
    )
}

fn cell(value: Option<f32>, unit: &str) -> String {
    match value {
        Some(value) => format!("{value:.0} {unit}"),
        None => "N/A".to_string(),
    }
}

fn memory_cell(memory: Option<Memory>) -> String {
    const GIB: f64 = (1u64 << 30) as f64;
    match memory {
        Some(Memory { used, total }) => {
            format!("{:.1} / {:>4.1} GiB", used as f64 / GIB, total as f64 / GIB)
        }
        None => "N/A".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    fn memory(used_tenths: u64, total: u64) -> Option<Memory> {
        Some(Memory {
            used: used_tenths * GIB / 10,
            total: total * GIB,
        })
    }

    #[test]
    fn renders_all_values_aligned() {
        let cpu = Reading {
            usage: Some(23.4),
            temp: Some(45.0),
            memory: memory(22, 16),
            power: None,
        };
        let gpu = Reading {
            usage: Some(100.0),
            temp: Some(101.0),
            memory: memory(1, 2),
            power: Some(185.4),
        };
        assert_eq!(
            render(cpu, gpu, None),
            "      Usage    Temp            Memory   Power\x1b[K\n\
             CPU    23 %   45 °C    2.2 / 16.0 GiB     N/A\x1b[K\n\
             GPU   100 %  101 °C    0.1 /  2.0 GiB   185 W\x1b[K\n"
        );
    }

    #[test]
    fn renders_missing_values_aligned() {
        let gpu = Reading {
            usage: Some(5.0),
            ..Reading::default()
        };
        assert_eq!(
            render(Reading::default(), gpu, None),
            "      Usage    Temp            Memory   Power\x1b[K\n\
             CPU     N/A     N/A               N/A     N/A\x1b[K\n\
             GPU     5 %     N/A               N/A     N/A\x1b[K\n"
        );
    }

    #[test]
    fn keeps_large_memory_in_its_column() {
        let cpu = Reading {
            memory: memory(1000, 128),
            ..Reading::default()
        };
        let screen = render(cpu, Reading::default(), None);
        let row = screen.lines().nth(1).unwrap();
        assert!(row.contains(" 100.0 / 128.0 GiB "), "{row:?}");
        assert_eq!(
            row.chars().count(),
            screen.lines().nth(2).unwrap().chars().count()
        );
    }

    #[test]
    fn appends_the_hint_as_a_last_line() {
        let screen = render(Reading::default(), Reading::default(), Some("do this"));
        let lines: Vec<&str> = screen.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[3], "do this\x1b[K");
        assert!(screen.ends_with('\n'));
    }
}
