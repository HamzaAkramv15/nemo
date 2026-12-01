// The scale of alerts (standard S-3): five severities with a fixed icon, colour and behaviour, and the message template every alert follows:
// what happened, why when it is known, what to do. The health service, notifications and the empty/error states speak this one language.
// Pure data here; the drawing takes the colours from the theme.

use crate::gfx::C;
use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Severity {
    Info,
    Success,
    Warning,
    Error,
    Critical,
}

impl Severity {
    /// the pixel icon of the severity (the set in `gfx::icon7`)
    pub fn icon(self) -> &'static str {
        match self {
            Severity::Info => "about",
            Severity::Success => "check",
            Severity::Warning => "bell",
            Severity::Error | Severity::Critical => "close",
        }
    }

    pub fn color(self, t: &Theme) -> C {
        match self {
            Severity::Info => t.text_dim,
            Severity::Success => t.ok,
            Severity::Warning => t.warn,
            Severity::Error | Severity::Critical => t.red,
        }
    }

    /// seconds a transient alert of this severity stays on screen before it goes by itself; `None`: until it is dealt with
    pub fn auto_dismiss(self) -> Option<u32> {
        match self {
            Severity::Info => Some(5),
            Severity::Success => Some(4),
            Severity::Warning => Some(10),
            Severity::Error | Severity::Critical => None,
        }
    }

    /// may it break through "do not disturb" and a fullscreen window? Only the critical ones.
    pub fn breaks_dnd(self) -> bool {
        self == Severity::Critical
    }
}

/// an alert in the template: what, why, fix (the last two may be empty), always readable as one text
#[derive(Clone, Debug)]
pub struct Alert {
    pub severity: Severity,
    pub what: String,
    pub why: String,
    pub fix: String,
}

impl Alert {
    /// the alert as one plain text for a screen reader or a log: «what. why. fix»
    pub fn plain(&self) -> String {
        [self.what.as_str(), self.why.as_str(), self.fix.as_str()].iter().filter(|s| !s.is_empty()).map(|s| s.trim_end_matches('.')).collect::<Vec<_>>().join(". ") + "."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_ordered_and_only_critical_breaks_through() {
        assert!(Severity::Info < Severity::Success && Severity::Success < Severity::Warning && Severity::Warning < Severity::Error && Severity::Error < Severity::Critical);
        assert!(Severity::Critical.breaks_dnd());
        assert!(!Severity::Error.breaks_dnd());
    }

    #[test]
    fn errors_stay_until_dealt_with_and_the_rest_go_by_themselves() {
        assert_eq!(Severity::Error.auto_dismiss(), None);
        assert_eq!(Severity::Critical.auto_dismiss(), None);
        assert!(Severity::Info.auto_dismiss().unwrap() < Severity::Warning.auto_dismiss().unwrap());
    }

    #[test]
    fn an_alert_reads_as_one_text() {
        let a = Alert { severity: Severity::Warning, what: "The disk is almost full.".into(), why: "3% is free".into(), fix: "Free some space".into() };
        assert_eq!(a.plain(), "The disk is almost full. 3% is free. Free some space.");
        let b = Alert { severity: Severity::Info, what: "Done".into(), why: String::new(), fix: String::new() };
        assert_eq!(b.plain(), "Done.");
    }
}
