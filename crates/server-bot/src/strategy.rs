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
    fn test_confirm_below_30() {
        assert_eq!(
            OrderDirection::confirm(Rsi::new(29.999).unwrap()),
            Some(OrderDirection::Short)
        );
    }

    #[test]
    fn test_confirm_30_at_lower_threshold() {
        assert_eq!(OrderDirection::confirm(Rsi::new(30.0).unwrap()), None);
    }

    #[test]
    fn test_confirm_70_at_upper_threshold() {
        assert_eq!(OrderDirection::confirm(Rsi::new(70.0).unwrap()), None);
    }

    #[test]
    fn test_confirm_above_70() {
        assert_eq!(
            OrderDirection::confirm(Rsi::new(70.001).unwrap()),
            Some(OrderDirection::Long)
        );
    }
}
