use super::{ArithmeticError, TypeParseError, Unit, parse::parse_decimal};
use rust_decimal::{
    Decimal,
    prelude::{FromPrimitive, ToPrimitive},
};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QuantityPrecise {
    HighPrecise(Decimal),
    LowPrecise(f64),
}

impl QuantityPrecise {
    fn as_f64(self) -> f64 {
        match self {
            Self::HighPrecise(d) => d.to_f64().unwrap_or(f64::NAN),
            Self::LowPrecise(f) => f,
        }
    }

    fn cmp_precise(self, other: Self) -> Option<Ordering> {
        match (self, other) {
            (Self::HighPrecise(a), Self::HighPrecise(b)) => Some(a.cmp(&b)),
            (a, b) => a.as_f64().partial_cmp(&b.as_f64()),
        }
    }

    pub(super) fn as_decimal(self) -> Result<Decimal, ArithmeticError> {
        match self {
            Self::HighPrecise(amount) => Ok(amount),
            Self::LowPrecise(value) if value.is_finite() && value > 0.0 => {
                let amount = Decimal::from_f64(value).ok_or(ArithmeticError::Overflow)?;
                if amount.is_zero() {
                    return Err(ArithmeticError::InvalidQuantity);
                }
                Ok(amount)
            }
            Self::LowPrecise(_) => Err(ArithmeticError::InvalidQuantity),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Quantity {
    value: QuantityPrecise,
    unit: Unit,
}

impl Quantity {
    pub fn parse(text: &str, unit: Unit) -> Result<Self, TypeParseError> {
        Ok(Self {
            value: QuantityPrecise::HighPrecise(parse_decimal(text, false)?),
            unit,
        })
    }

    pub fn new_low_precise(value: f64, unit: Unit) -> Self {
        Self {
            value: QuantityPrecise::LowPrecise(value),
            unit,
        }
    }

    #[must_use]
    pub const fn value(self) -> QuantityPrecise {
        self.value
    }

    #[must_use]
    pub const fn unit(self) -> Unit {
        self.unit
    }

    #[must_use]
    pub fn to_f64(self) -> Option<f64> {
        match self.value {
            QuantityPrecise::HighPrecise(d) => d.to_f64(),
            QuantityPrecise::LowPrecise(f) => Some(f),
        }
    }
}

impl PartialEq for Quantity {
    fn eq(&self, other: &Self) -> bool {
        self.unit == other.unit && self.value.cmp_precise(other.value) == Some(Ordering::Equal)
    }
}

impl PartialOrd for Quantity {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        if self.unit != other.unit {
            return None;
        }
        self.value.cmp_precise(other.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Asset, Currency};

    #[test]
    fn test_parse_positive_asset_quantity() {
        let unit = Unit::Asset(Asset::BTC);
        let quantity = Quantity::parse("2.5", unit).unwrap();
        assert_eq!(
            quantity.value(),
            QuantityPrecise::HighPrecise(Decimal::new(25, 1))
        );
        assert_eq!(quantity.unit(), unit);
    }

    #[test]
    fn test_parse_zero_at_excluded_lower_bound() {
        let unit = Unit::Asset(Asset::BTC);
        assert_eq!(Quantity::parse("0", unit), Err(TypeParseError::NonPositive));
    }

    #[test]
    fn test_partial_cmp_same_asset_unit() {
        let unit = Unit::Asset(Asset::BTC);
        let one = Quantity::parse("1", unit).unwrap();
        let two = Quantity::parse("2", unit).unwrap();
        assert!(one < two);
    }

    #[test]
    fn test_partial_cmp_asset_and_currency_units() {
        let unit = Unit::Asset(Asset::BTC);
        let two = Quantity::parse("2", unit).unwrap();
        let cash = Quantity::parse("2", Unit::Currency(Currency::USDT)).unwrap();
        assert_eq!(two.partial_cmp(&cash), None);
    }

    #[test]
    fn test_eq_mixed_precision_halves() {
        let unit = Unit::Asset(Asset::BTC);
        let decimal = Quantity::parse("0.5", unit).unwrap();
        let float = Quantity::new_low_precise(0.5, unit);
        assert_eq!(float, decimal);
        assert_eq!(decimal, float);
    }

    #[test]
    fn test_to_f64_exact_decimal_half() {
        let unit = Unit::Asset(Asset::BTC);
        let decimal = Quantity::parse("0.5", unit).unwrap();
        assert_eq!(decimal.to_f64(), Some(0.5));
    }

    #[test]
    fn test_to_f64_binary_half() {
        let unit = Unit::Asset(Asset::BTC);
        let float = Quantity::new_low_precise(0.5, unit);
        assert_eq!(float.to_f64(), Some(0.5));
    }

    #[test]
    fn test_partial_cmp_nan_and_finite_decimal() {
        let unit = Unit::Asset(Asset::BTC);
        let decimal = Quantity::parse("0.5", unit).unwrap();
        let nan = Quantity::new_low_precise(f64::NAN, unit);
        assert_eq!(nan.partial_cmp(&decimal), None);
    }

    #[test]
    fn test_partial_cmp_two_to_53_and_next_decimal_integer() {
        let unit = Unit::Asset(Asset::BTC);
        let exact = Quantity::parse("9007199254740992", unit).unwrap();
        let next = Quantity::parse("9007199254740993", unit).unwrap();
        let float = Quantity::new_low_precise(9007199254740992.0, unit);
        assert_eq!(exact, float);
        assert!(exact < next);
        assert_eq!(float, next);
        assert_eq!(float.partial_cmp(&next), Some(Ordering::Equal));
        assert_eq!(next.partial_cmp(&float), Some(Ordering::Equal));
    }
}
