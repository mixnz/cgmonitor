//! Screen layout.

/// One row of values; `None` renders as `N/A`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    /// Usage in percent.
    pub usage: Option<f32>,
    /// Temperature in degrees Celsius.
    pub temp: Option<f32>,
}

/// Three lines of output, each ending in clear-to-end-of-line.
pub fn render(cpu: Reading, gpu: Reading) -> String {
    format!(
        "      Usage    Temp\x1b[K\n{}{}",
        row("CPU", cpu),
        row("GPU", gpu)
    )
}

fn row(name: &str, reading: Reading) -> String {
    format!(
        "{name}{:>8}{:>8}\x1b[K\n",
        cell(reading.usage, "%"),
        cell(reading.temp, "°C")
    )
}

fn cell(value: Option<f32>, unit: &str) -> String {
    match value {
        Some(value) => format!("{value:.0} {unit}"),
        None => "N/A".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_values_aligned() {
        let cpu = Reading {
            usage: Some(23.4),
            temp: Some(45.0),
        };
        let gpu = Reading {
            usage: Some(100.0),
            temp: Some(101.0),
        };
        assert_eq!(
            render(cpu, gpu),
            "      Usage    Temp\x1b[K\n\
             CPU    23 %   45 °C\x1b[K\n\
             GPU   100 %  101 °C\x1b[K\n"
        );
    }

    #[test]
    fn renders_missing_values_aligned() {
        let gpu = Reading {
            usage: Some(5.0),
            temp: None,
        };
        assert_eq!(
            render(Reading::default(), gpu),
            "      Usage    Temp\x1b[K\n\
             CPU     N/A     N/A\x1b[K\n\
             GPU     5 %     N/A\x1b[K\n"
        );
    }
}
