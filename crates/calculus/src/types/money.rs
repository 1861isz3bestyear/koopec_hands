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
    fn parses_zero_and_preserves_currency() {
        let money = Money::parse("0", Currency::USDT).unwrap();
        assert_eq!(money.amount(), Decimal::ZERO);
        assert_eq!(money.currency(), Currency::USDT);
    }

    #[test]
    fn adds_subtracts_and_orders_amounts() {
        let one = Money::parse("1", Currency::USDT).unwrap();
        let two = Money::parse("2", Currency::USDT).unwrap();
        let three = Money::parse("3", Currency::USDT).unwrap();

        assert!(one < two);
        assert_eq!(one + two, Ok(three));
        assert_eq!(three - two, Ok(one));
        assert_eq!((one - one).unwrap().amount(), Decimal::ZERO);
        assert_eq!(one - two, Err(ArithmeticError::InsufficientAmount));
    }

    #[test]
    fn addition_reports_overflow() {
        let max = Money::parse("79228162514264337593543950335", Currency::USDT).unwrap();
        let one = Money::parse("1", Currency::USDT).unwrap();
        assert_eq!(max + one, Err(ArithmeticError::Overflow));
    }

    #[test]
    fn values_quantity_in_the_instrument_currency() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        let price = Price::parse("100.5", ticker).unwrap();
        let quantity = Quantity::parse("2", Unit::Asset(Asset::BTC)).unwrap();
        let cash = Quantity::parse("2", Unit::Currency(Currency::USDT)).unwrap();
        let expected = Money::parse("201", Currency::USDT).unwrap();

        assert_eq!(quantity * price, Ok(expected));
        assert_eq!(cash * price, Err(ArithmeticError::UnitMismatch));
    }

    #[test]
    fn multiplication_reports_overflow() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        let price = Price::parse("79228162514264337593543950335", ticker).unwrap();
        let quantity = Quantity::parse("2", Unit::Asset(Asset::BTC)).unwrap();
        assert_eq!(quantity * price, Err(ArithmeticError::Overflow));
    }
}
