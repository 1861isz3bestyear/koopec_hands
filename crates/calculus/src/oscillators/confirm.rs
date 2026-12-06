use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trenary {
    Long,
    Short,
    None,
}

impl fmt::Display for Trenary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Long => "Long",
            Self::Short => "Short",
            Self::None => "None",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fmt_long() {
        assert_eq!(Trenary::Long.to_string(), "Long");
    }

    #[test]
    fn test_fmt_short() {
        assert_eq!(Trenary::Short.to_string(), "Short");
    }

    #[test]
    fn test_fmt_none() {
        assert_eq!(Trenary::None.to_string(), "None");
    }
}
