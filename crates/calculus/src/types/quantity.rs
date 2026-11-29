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
    fn parses_positive_quantities_in_the_given_unit() {
        let unit = Unit::Asset(Asset::BTC);
        let quantity = Quantity::parse("2.5", unit).unwrap();

        assert_eq!(quantity.value(), Decimal::new(25, 1));
        assert_eq!(quantity.unit(), unit);
        assert_eq!(Quantity::parse("0", unit), Err(TypeParseError::NonPositive));
    }

    #[test]
    fn compares_quantities_only_within_the_same_unit() {
        let unit = Unit::Asset(Asset::BTC);
        let one = Quantity::parse("1", unit).unwrap();
        let two = Quantity::parse("2", unit).unwrap();
        let cash = Quantity::parse("2", Unit::Currency(Currency::USDT)).unwrap();

        assert!(one < two);
        assert_eq!(two.partial_cmp(&cash), None);
    }
}
