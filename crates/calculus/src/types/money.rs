use super::{
    ArithmeticError, Currency, Price, Quantity, TypeParseError, Unit, parse::parse_decimal,
};
use rust_decimal::Decimal;
use std::{
    cmp::Ordering,
    ops::{Add, Mul, Sub},
};
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Money {
    amount: Decimal,
    currency: Currency,
}
impl Money {
    pub fn parse(text: &str, currency: Currency) -> Result<Self, TypeParseError> {
        Ok(Self {
            amount: parse_decimal(text, true)?,
            currency,
        })
    }
    #[must_use]
    pub const fn amount(self) -> Decimal {
        self.amount
    }
    #[must_use]
    pub const fn currency(self) -> Currency {
        self.currency
    }
}
impl PartialOrd for Money {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        (self.currency == other.currency).then(|| self.amount.cmp(&other.amount))
    }
}
impl Add for Money {
    type Output = Result<Self, ArithmeticError>;
    fn add(self, rhs: Self) -> Self::Output {
        if self.currency != rhs.currency {
            return Err(ArithmeticError::UnitMismatch);
        }
        Ok(Self {
            amount: self
                .amount
                .checked_add(rhs.amount)
                .ok_or(ArithmeticError::Overflow)?,
            currency: self.currency,
        })
    }
}

impl Sub for Money {
    type Output = Result<Self, ArithmeticError>;
    fn sub(self, rhs: Self) -> Self::Output {
        if self.currency != rhs.currency {
            return Err(ArithmeticError::UnitMismatch);
        }
        if self.amount < rhs.amount {
            return Err(ArithmeticError::InsufficientAmount);
        }
        Ok(Self {
            amount: self
                .amount
                .checked_sub(rhs.amount)
                .ok_or(ArithmeticError::Overflow)?,
            currency: self.currency,
        })
    }
}

impl Mul<Price> for Quantity {
    type Output = Result<Money, ArithmeticError>;
    fn mul(self, price: Price) -> Self::Output {
        if self.unit() != Unit::Asset(price.instrument().asset()) {
            return Err(ArithmeticError::UnitMismatch);
        }
        Ok(Money {
            amount: self
                .value()
                .as_decimal()?
                .checked_mul(price.value())
                .ok_or(ArithmeticError::Overflow)?,
            currency: price.instrument().currency(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Asset, Ticker};

    #[test]
    fn test_parse_zero_usdt() {
        let money = Money::parse("0", Currency::USDT).unwrap();
        assert_eq!(money.amount(), Decimal::ZERO);
        assert_eq!(money.currency(), Currency::USDT);
    }

    #[test]
    fn test_partial_cmp_unequal_usdt_amounts() {
        let one = Money::parse("1", Currency::USDT).unwrap();
        let two = Money::parse("2", Currency::USDT).unwrap();
        assert!(one < two);
    }

    #[test]
    fn test_add_positive_usdt_amounts() {
        let one = Money::parse("1", Currency::USDT).unwrap();
        let two = Money::parse("2", Currency::USDT).unwrap();
        let three = Money::parse("3", Currency::USDT).unwrap();
        assert_eq!(one + two, Ok(three));
    }

    #[test]
    fn test_sub_debit_below_balance() {
        let one = Money::parse("1", Currency::USDT).unwrap();
        let two = Money::parse("2", Currency::USDT).unwrap();
        let three = Money::parse("3", Currency::USDT).unwrap();
        assert_eq!(three - two, Ok(one));
    }

    #[test]
    fn test_sub_debit_equal_to_balance() {
        let one = Money::parse("1", Currency::USDT).unwrap();
        assert_eq!((one - one).unwrap().amount(), Decimal::ZERO);
    }

    #[test]
    fn test_sub_debit_above_balance() {
        let one = Money::parse("1", Currency::USDT).unwrap();
        let two = Money::parse("2", Currency::USDT).unwrap();
        assert_eq!(one - two, Err(ArithmeticError::InsufficientAmount));
    }

    #[test]
    fn test_add_decimal_max_plus_one() {
        let max = Money::parse("79228162514264337593543950335", Currency::USDT).unwrap();
        let one = Money::parse("1", Currency::USDT).unwrap();
        assert_eq!(max + one, Err(ArithmeticError::Overflow));
    }

    #[test]
    fn test_mul_matching_asset_unit() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        let price = Price::parse("100.5", ticker).unwrap();
        let quantity = Quantity::parse("2", Unit::Asset(Asset::BTC)).unwrap();
        let expected = Money::parse("201", Currency::USDT).unwrap();
        assert_eq!(quantity * price, Ok(expected));
    }

    #[test]
    fn test_mul_quote_currency_quantity() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        let price = Price::parse("100.5", ticker).unwrap();
        let cash = Quantity::parse("2", Unit::Currency(Currency::USDT)).unwrap();
        assert_eq!(cash * price, Err(ArithmeticError::UnitMismatch));
    }

    #[test]
    fn test_mul_decimal_max_times_two() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        let price = Price::parse("79228162514264337593543950335", ticker).unwrap();
        let quantity = Quantity::parse("2", Unit::Asset(Asset::BTC)).unwrap();
        assert_eq!(quantity * price, Err(ArithmeticError::Overflow));
    }

    #[test]
    fn test_mul_fractional_products_beyond_input_scale() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        let price = Price::parse("0.00000001", ticker).unwrap();
        let unit = Unit::Asset(Asset::BTC);
        let quantity = Quantity::parse("0.00000001", unit).unwrap();
        assert_eq!((quantity * price).unwrap().amount(), Decimal::new(1, 16));
        let half = Quantity::new_low_precise(0.5, unit);
        assert_eq!((half * price).unwrap().amount(), Decimal::new(5, 9));
    }

    fn value_at_unit_price(value: f64, unit: Unit) -> Result<Money, ArithmeticError> {
        let price = Price::parse("1", Ticker::new(Asset::BTC, Currency::USDT)).unwrap();
        Quantity::new_low_precise(value, unit) * price
    }

    #[test]
    fn test_mul_nonpositive_float_quantity() {
        for value in [-1.0, 0.0] {
            assert_eq!(
                value_at_unit_price(value, Unit::Asset(Asset::BTC)),
                Err(ArithmeticError::InvalidQuantity)
            );
        }
    }

    #[test]
    fn test_mul_nonfinite_float_quantity() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                value_at_unit_price(value, Unit::Asset(Asset::BTC)),
                Err(ArithmeticError::InvalidQuantity)
            );
        }
    }

    #[test]
    fn test_mul_float_quantity_below_decimal_range() {
        assert_eq!(
            value_at_unit_price(1e-100, Unit::Asset(Asset::BTC)),
            Err(ArithmeticError::InvalidQuantity)
        );
    }

    #[test]
    fn test_mul_float_quantity_above_decimal_range() {
        assert_eq!(
            value_at_unit_price(f64::MAX, Unit::Asset(Asset::BTC)),
            Err(ArithmeticError::Overflow)
        );
    }

    #[test]
    fn test_mul_nonfinite_quantity_in_wrong_unit() {
        assert_eq!(
            value_at_unit_price(f64::NAN, Unit::Currency(Currency::USDT)),
            Err(ArithmeticError::UnitMismatch)
        );
    }

    #[test]
    fn test_sub_debits_one_quantum_above_below_and_at_balance() {
        let usdt = |text| Money::parse(text, Currency::USDT).unwrap();
        let balance = (usdt("10") - usdt("3.25")).unwrap();
        assert_eq!(
            balance - usdt("6.75000001"),
            Err(ArithmeticError::InsufficientAmount)
        );
        assert_eq!(balance - usdt("6.74999999"), Ok(usdt("0.00000001")));
        assert_eq!(balance - usdt("6.75"), Ok(usdt("0")));
    }
}
