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
