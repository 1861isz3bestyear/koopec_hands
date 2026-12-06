use calculus::oscillators::{confirm::Trenary, rsi::Rsi};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderDirection {
    Short,
    Long,
}

impl OrderDirection {
    pub fn confirm(rsi: Rsi) -> Option<Self> {
        match rsi.confirm() {
            Trenary::Long => Some(Self::Long),
            Trenary::Short => Some(Self::Short),
            Trenary::None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_confirm_directional_and_neutral_readings() {
        for (value, expected) in [
            (25.0, Some(OrderDirection::Short)),
            (50.0, None),
            (75.0, Some(OrderDirection::Long)),
        ] {
            assert_eq!(OrderDirection::confirm(Rsi::new(value).unwrap()), expected);
        }
    }
}
