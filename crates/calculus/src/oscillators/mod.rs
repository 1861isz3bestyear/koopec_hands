use rust_decimal::Decimal;
mod bid_ask;
pub use bid_ask::{BookLevel, book_rate};
pub mod five_minute;
pub mod wilder_rsi;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Imbalance(f64);

impl Imbalance {
    pub fn new(value: f64) -> Option<Self> {
        (-1.0..=1.0).contains(&value).then_some(Self(value))
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn from_depths(bids: Decimal, asks: Decimal) -> Result<Option<Self>, OscillatorError> {
        if bids < Decimal::ZERO || asks < Decimal::ZERO {
            return Err(OscillatorError::Arithmetic);
        }
        let total = bids.checked_add(asks).ok_or(OscillatorError::Arithmetic)?;
        if total.is_zero() {
            return Ok(None);
        }
        let difference = bids.checked_sub(asks).ok_or(OscillatorError::Arithmetic)?;
        let value = difference
            .checked_div(total)
            .ok_or(OscillatorError::Arithmetic)?;
        Ok(Some(Self(value.as_f64())))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rsi(f64);

impl Rsi {
    pub fn new(value: f64) -> Option<Self> {
        (0.0..=100.0).contains(&value).then_some(Self(value))
    }

    pub fn value(self) -> f64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy)]
pub enum OscillatorError {
    Arithmetic,
}

#[cfg(test)]
mod tests {
    use super::*;

    mod imbalance {
        use super::*;
        #[test]
        fn test_new_at_and_inside_limits() {
            for value in [
                -1.0_f64,
                (-1.0_f64).next_up(),
                (1.0_f64).next_down(),
                1.0_f64,
            ] {
                assert_eq!(Imbalance::new(value).unwrap().value(), value);
            }
        }
        #[test]
        fn test_new_immediately_outside_limits() {
            for value in [(-1.0_f64).next_down(), (1.0_f64).next_up()] {
                assert_eq!(Imbalance::new(value), None);
            }
        }
        #[test]
        fn test_new_nonfinite_values() {
            for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(Imbalance::new(value), None);
            }
        }
    }

    mod rsi {
        use super::*;
        #[test]
        fn test_new_at_and_inside_limits() {
            for value in [
                0.0_f64,
                (0.0_f64).next_up(),
                (100.0_f64).next_down(),
                100.0_f64,
            ] {
                assert_eq!(Rsi::new(value).unwrap().value(), value);
            }
        }
        #[test]
        fn test_new_immediately_outside_limits() {
            for value in [(0.0_f64).next_down(), (100.0_f64).next_up()] {
                assert_eq!(Rsi::new(value), None);
            }
        }
        #[test]
        fn test_new_nonfinite_values() {
            for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(Rsi::new(value), None);
            }
        }
    }
    #[test]
    fn test_from_depths_balanced() {
        let result = Imbalance::from_depths(Decimal::from(5), Decimal::from(5)).unwrap();
        assert_eq!(result.map(Imbalance::value), Some(0.0));
    }
    #[test]
    fn test_from_depths_empty() {
        let result = Imbalance::from_depths(Decimal::from(0), Decimal::from(0)).unwrap();
        assert_eq!(result.map(Imbalance::value), None);
    }
    #[test]
    fn test_from_depths_bid_only() {
        let result = Imbalance::from_depths(Decimal::from(4), Decimal::from(0)).unwrap();
        assert_eq!(result.map(Imbalance::value), Some(1.0));
    }
    #[test]
    fn test_from_depths_ask_only() {
        let result = Imbalance::from_depths(Decimal::from(0), Decimal::from(4)).unwrap();
        assert_eq!(result.map(Imbalance::value), Some(-1.0));
    }
    #[test]
    fn test_from_depths_ask_heavy() {
        let result = Imbalance::from_depths(Decimal::from(2), Decimal::from(8)).unwrap();
        assert_eq!(result.map(Imbalance::value), Some(-0.6));
    }
    #[test]
    fn test_from_depths_negative_bid() {
        assert!(matches!(
            Imbalance::from_depths(Decimal::NEGATIVE_ONE, Decimal::ONE),
            Err(OscillatorError::Arithmetic)
        ));
    }
    #[test]
    fn test_from_depths_negative_ask() {
        assert!(matches!(
            Imbalance::from_depths(Decimal::ONE, Decimal::NEGATIVE_ONE),
            Err(OscillatorError::Arithmetic)
        ));
    }
    #[test]
    fn test_from_depths_total_above_decimal_max() {
        assert!(matches!(
            Imbalance::from_depths(Decimal::MAX, Decimal::ONE),
            Err(OscillatorError::Arithmetic)
        ));
    }
}
