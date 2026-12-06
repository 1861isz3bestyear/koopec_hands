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
