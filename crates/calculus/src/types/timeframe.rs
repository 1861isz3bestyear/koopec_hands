use std::fmt;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeFrame {
    M1,
    #[default]
    M5,
    M15,
    H1,
}

impl TimeFrame {
    pub const fn as_secs(self) -> u64 {
        match self {
            Self::M1 => 60,
            Self::M5 => 300,
            Self::M15 => 900,
            Self::H1 => 3_600,
        }
    }
}

impl fmt::Display for TimeFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::M1 => "1m",
            Self::M5 => "5m",
            Self::M15 => "15m",
            Self::H1 => "1h",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fmt_m1() {
        assert_eq!(TimeFrame::M1.to_string(), "1m");
    }

    #[test]
    fn test_fmt_m5() {
        assert_eq!(TimeFrame::M5.to_string(), "5m");
    }

    #[test]
    fn test_fmt_m15() {
        assert_eq!(TimeFrame::M15.to_string(), "15m");
    }

    #[test]
    fn test_fmt_h1() {
        assert_eq!(TimeFrame::H1.to_string(), "1h");
    }
}
