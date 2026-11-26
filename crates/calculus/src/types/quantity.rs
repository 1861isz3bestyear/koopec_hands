use super::{TypeParseError, Unit, parse::parse_decimal};
use rust_decimal::Decimal;
use std::cmp::Ordering;
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Quantity {
    value: Decimal,
    unit: Unit,
}
impl Quantity {
    pub fn parse(text: &str, unit: Unit) -> Result<Self, TypeParseError> {
        Ok(Self {
            value: parse_decimal(text, false)?,
            unit,
        })
    }
    #[must_use]
    pub const fn value(self) -> Decimal {
        self.value
    }
    #[must_use]
    pub const fn unit(self) -> Unit {
        self.unit
    }
}
impl PartialOrd for Quantity {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        (self.unit == other.unit).then(|| self.value.cmp(&other.value))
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
