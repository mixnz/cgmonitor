//! Rules for CPU temperature through the PawnIO driver (Windows).

/// What stands between the user and a CPU temperature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Access {
    Available,
    NeedsAdmin,
    NeedsDriver,
    /// Not an Intel CPU: nothing to suggest.
    Unsupported,
}

pub fn access(intel: bool, elevated: bool, installed: bool) -> Access {
    match (intel, elevated, installed) {
        (false, ..) => Access::Unsupported,
        (true, false, _) => Access::NeedsAdmin,
        (true, true, false) => Access::NeedsDriver,
        (true, true, true) => Access::Available,
    }
}

/// The line shown under the table, if the user can do something about it.
pub fn hint(access: Access) -> Option<&'static str> {
    (access == Access::NeedsAdmin).then_some("CPU temp: run as administrator")
}

/// Degrees from `IA32_TEMPERATURE_TARGET` and `IA32_PACKAGE_THERM_STATUS`.
pub fn package_temp(target: u64, status: u64) -> Option<f32> {
    let maximum = (target >> 16) & 0xff;
    let below_maximum = (status >> 16) & 0x7f;
    (maximum > 0 && below_maximum < maximum).then(|| (maximum - below_maximum) as f32)
}

pub fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_depends_on_vendor_then_rights_then_driver() {
        assert_eq!(access(false, true, true), Access::Unsupported);
        assert_eq!(access(true, false, true), Access::NeedsAdmin);
        assert_eq!(access(true, false, false), Access::NeedsAdmin);
        assert_eq!(access(true, true, false), Access::NeedsDriver);
        assert_eq!(access(true, true, true), Access::Available);
    }

    #[test]
    fn only_missing_rights_get_a_hint() {
        assert_eq!(
            hint(Access::NeedsAdmin),
            Some("CPU temp: run as administrator")
        );
        for other in [Access::Available, Access::NeedsDriver, Access::Unsupported] {
            assert_eq!(hint(other), None, "{other:?}");
        }
    }

    #[test]
    fn temperature_is_the_target_minus_the_readout() {
        // TjMax 100 in bits 16..24; readout 38 in bits 16..23, other bits ignored.
        assert_eq!(
            package_temp(100 << 16, (38 << 16) | 0x8000_0800),
            Some(62.0)
        );
    }

    #[test]
    fn nonsense_registers_give_none() {
        assert_eq!(package_temp(0, 38 << 16), None);
        assert_eq!(package_temp(90 << 16, 100 << 16), None);
    }

    #[test]
    fn only_an_explicit_yes_installs() {
        for yes in ["y\n", "Y\r\n", " yes "] {
            assert!(is_yes(yes), "{yes:?}");
        }
        for no in ["", "\n", "n\n", "yep", "no"] {
            assert!(!is_yes(no), "{no:?}");
        }
    }
}
