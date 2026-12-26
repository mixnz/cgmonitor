//! Screen layout.

use crate::procs::{Lists, Row};

/// Temperatures from which a value turns yellow, then red, in degrees Celsius.
const WARM: f32 = 75.0;
const HOT: f32 = 85.0;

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

/// Highest temperature and power since the start; the other fields stay empty.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Peaks {
    pub cpu: Reading,
    pub gpu: Reading,
}

impl Peaks {
    /// Lines the peaks add under the table.
    pub const LINES: usize = 2;

    pub fn update(&mut self, cpu: Reading, gpu: Reading) {
        for (peak, now) in [(&mut self.cpu, cpu), (&mut self.gpu, gpu)] {
            peak.temp = highest(peak.temp, now.temp);
            peak.power = highest(peak.power, now.power);
        }
    }
}

fn highest(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        _ => a.or(b),
    }
}

/// Everything one screen shows.
#[derive(Default)]
pub struct Screen<'a> {
    pub cpu: Reading,
    pub gpu: Reading,
    pub peaks: Option<&'a Peaks>,
    pub lists: Option<&'a Lists>,
    /// Rows of each process list; 0 hides the lists.
    pub length: usize,
    pub hint: Option<&'a str>,
    /// Colour warm and hot temperatures.
    pub color: bool,
}

/// The table, the peaks, the process lists and the hint line, as far as each is wanted;
/// every line ends in clear-to-end-of-line.
pub fn render(view: &Screen) -> String {
    let &Screen {
        cpu,
        gpu,
        peaks,
        lists,
        length,
        hint,
        color,
    } = view;
    let mut screen = format!(
        "      Usage    Temp{:>18}{:>8}\x1b[K\n{}{}",
        "Memory",
        "Power",
        row("CPU", cpu, color),
        row("GPU", gpu, color)
    );
    if let Some(peaks) = peaks {
        screen.push_str(&peak_row("CPU", peaks.cpu, color));
        screen.push_str(&peak_row("GPU", peaks.gpu, color));
    }
    if let Some(lists) = lists.filter(|_| length > 0) {
        list(
            &mut screen,
            ["Top CPU", "CPU", "RAM"],
            lists.cpu.as_deref(),
            length,
        );
        list(
            &mut screen,
            ["Top GPU", "GPU", "VRAM"],
            lists.gpu.as_deref(),
            length,
        );
    }
    if let Some(hint) = hint {
        screen.push_str(&format!("{hint}\x1b[K\n"));
    }
    screen
}

/// A blank line, a header and `length` lines, so the layout never changes height.
fn list(screen: &mut String, titles: [&str; 3], rows: Option<&[Row]>, length: usize) {
    let [title, usage, memory] = titles;
    screen.push_str(&format!(
        "\x1b[K\n{:>7}  {title:<18}{usage:>8}{memory:>10}\x1b[K\n",
        "PID"
    ));
    for index in 0..length {
        let line = match rows {
            Some(rows) => rows.get(index).map(process_row).unwrap_or_default(),
            None if index == 0 => format!("{:>7}  N/A", ""),
            None => String::new(),
        };
        screen.push_str(&line);
        screen.push_str("\x1b[K\n");
    }
}

fn process_row(row: &Row) -> String {
    // A process picks its own name: control characters could drive the terminal.
    let name: String = row
        .name
        .chars()
        .filter(|c| !c.is_control())
        .take(17)
        .collect();
    format!(
        "{:>7}  {name:<18}{:>8}{:>10}",
        row.pid,
        row.usage
            .map_or_else(|| "N/A".to_string(), |percent| format!("{percent:.1} %")),
        size_cell(row.memory)
    )
}

fn size_cell(bytes: Option<u64>) -> String {
    const MIB: u64 = 1 << 20;
    match bytes {
        Some(bytes) if bytes >= 1024 * MIB => {
            format!("{:.1} GiB", bytes as f64 / (1024 * MIB) as f64)
        }
        Some(bytes) => format!("{} MiB", bytes / MIB),
        None => "N/A".to_string(),
    }
}

/// Temperature and power under the same columns as the table.
fn peak_row(name: &str, peak: Reading, color: bool) -> String {
    format!(
        "Peak {name}{:>3}{}{:>18}{:>8}\x1b[K\n",
        "",
        temp_cell(peak.temp, color),
        "",
        cell(peak.power, "W")
    )
}

/// The temperature column, already padded, so escape codes do not shift anything.
fn temp_cell(temp: Option<f32>, color: bool) -> String {
    let text = format!("{:>8}", cell(temp, "°C"));
    // Judged by the rounded number, which is what the screen shows.
    let code = match temp.map(f32::round) {
        Some(degrees) if color && degrees >= HOT => "31",
        Some(degrees) if color && degrees >= WARM => "33",
        _ => return text,
    };
    format!("\x1b[{code}m{text}\x1b[0m")
}

fn row(name: &str, reading: Reading, color: bool) -> String {
    format!(
        "{name}{:>8}{}{:>18}{:>8}\x1b[K\n",
        cell(reading.usage, "%"),
        temp_cell(reading.temp, color),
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

    fn table(cpu: Reading, gpu: Reading, hint: Option<&str>) -> String {
        render(&Screen {
            cpu,
            gpu,
            hint,
            ..Screen::default()
        })
    }

    fn heat(temp: Option<f32>, power: Option<f32>) -> Reading {
        Reading {
            temp,
            power,
            ..Reading::default()
        }
    }

    #[test]
    fn hot_temperatures_are_coloured_without_moving_columns() {
        let peaks = Peaks {
            cpu: heat(Some(74.4), None),
            gpu: heat(Some(90.0), None),
        };
        let mut view = Screen {
            cpu: heat(Some(74.6), None),
            gpu: heat(Some(85.0), None),
            peaks: Some(&peaks),
            ..Screen::default()
        };
        let plain = render(&view);
        assert!(!plain.contains("\x1b[3"), "{plain:?}");
        view.color = true;
        let coloured = render(&view);
        let lines: Vec<&str> = coloured.lines().collect();
        // Coloured by the number shown: 74.6 reads 75, 74.4 reads 74.
        assert!(
            lines[1].contains("\x1b[33m   75 °C\x1b[0m"),
            "{:?}",
            lines[1]
        );
        assert!(
            lines[2].contains("\x1b[31m   85 °C\x1b[0m"),
            "{:?}",
            lines[2]
        );
        assert!(!lines[3].contains("\x1b[3"), "{:?}", lines[3]);
        assert!(
            lines[4].contains("\x1b[31m   90 °C\x1b[0m"),
            "{:?}",
            lines[4]
        );
        let stripped = coloured
            .replace("\x1b[33m", "")
            .replace("\x1b[31m", "")
            .replace("\x1b[0m", "");
        assert_eq!(stripped, plain);
    }

    #[test]
    fn peaks_keep_the_highest_value_seen() {
        let mut peaks = Peaks::default();
        peaks.update(heat(Some(40.0), None), heat(Some(70.0), Some(100.0)));
        peaks.update(heat(Some(80.0), Some(30.0)), heat(Some(60.0), Some(175.0)));
        peaks.update(heat(None, Some(10.0)), heat(None, None));
        assert_eq!(peaks.cpu, heat(Some(80.0), Some(30.0)));
        assert_eq!(peaks.gpu, heat(Some(70.0), Some(175.0)));
    }

    #[test]
    fn peaks_sit_under_their_columns() {
        let peaks = Peaks {
            cpu: heat(Some(72.0), None),
            gpu: heat(Some(101.0), Some(185.0)),
        };
        let screen = render(&Screen {
            peaks: Some(&peaks),
            ..Screen::default()
        });
        let lines: Vec<&str> = screen.lines().skip(3).collect();
        assert_eq!(
            lines,
            [
                "Peak CPU      72 °C                       N/A\x1b[K",
                "Peak GPU     101 °C                     185 W\x1b[K",
            ]
        );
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
            table(cpu, gpu, None),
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
            table(Reading::default(), gpu, None),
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
        let screen = table(cpu, Reading::default(), None);
        let row = screen.lines().nth(1).unwrap();
        assert!(row.contains(" 100.0 / 128.0 GiB "), "{row:?}");
        assert_eq!(
            row.chars().count(),
            screen.lines().nth(2).unwrap().chars().count()
        );
    }

    #[test]
    fn appends_the_hint_as_a_last_line() {
        let screen = table(Reading::default(), Reading::default(), Some("do this"));
        let lines: Vec<&str> = screen.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[3], "do this\x1b[K");
        assert!(screen.ends_with('\n'));
    }

    fn process(pid: u32, name: &str, memory: u64) -> Row {
        Row {
            pid,
            name: name.to_string(),
            usage: Some(12.4),
            memory: Some(memory),
        }
    }

    #[test]
    fn lists_have_a_fixed_height_before_the_hint() {
        let lists = Lists {
            cpu: Some(vec![process(4242, "python", 4 * GIB + GIB / 10)]),
            gpu: None,
        };
        let screen = render(&Screen {
            lists: Some(&lists),
            length: 2,
            hint: Some("do this"),
            ..Screen::default()
        });
        let lines: Vec<&str> = screen.lines().skip(3).collect();
        assert_eq!(
            lines,
            [
                "\x1b[K",
                "    PID  Top CPU                CPU       RAM\x1b[K",
                "   4242  python              12.4 %   4.1 GiB\x1b[K",
                "\x1b[K",
                "\x1b[K",
                "    PID  Top GPU                GPU      VRAM\x1b[K",
                "         N/A\x1b[K",
                "\x1b[K",
                "do this\x1b[K",
            ]
        );
    }

    #[test]
    fn process_names_are_cleaned_and_cut() {
        let lists = Lists {
            cpu: Some(vec![process(
                1,
                "a\x1b]0;x\x07\nvery-long-process-name",
                300 << 20,
            )]),
            gpu: Some(Vec::new()),
        };
        let screen = render(&Screen {
            lists: Some(&lists),
            length: 1,
            ..Screen::default()
        });
        assert_eq!(
            screen.lines().nth(5).unwrap(),
            "      1  a]0;xvery-long-pr   12.4 %   300 MiB\x1b[K"
        );
    }
}
