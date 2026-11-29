use super::{Ticker, TypeParseError, parse::parse_decimal};
use rust_decimal::Decimal;
use std::cmp::Ordering;
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Price {
    value: Decimal,
    instrument: Ticker,
}
impl Price {
    pub fn parse(text: &str, instrument: Ticker) -> Result<Self, TypeParseError> {
        Ok(Self {
            value: parse_decimal(text, false)?,
            instrument,
        })
    }
    #[must_use]
    pub const fn value(self) -> Decimal {
        self.value
    }
    #[must_use]
    pub const fn instrument(self) -> Ticker {
        self.instrument
    }
}
impl PartialOrd for Price {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        (self.instrument == other.instrument).then(|| self.value.cmp(&other.value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Asset, Currency};

    #[test]
    fn test_parse_positive_instrument_price() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        let price = Price::parse("2.5", ticker).unwrap();
        assert_eq!(price.value(), Decimal::new(25, 1));
        assert_eq!(price.instrument(), ticker);
    }

    #[test]
    fn test_partial_cmp_unequal_positive_prices() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        let price = Price::parse("2.5", ticker).unwrap();
        assert!(price > Price::parse("2", ticker).unwrap());
    }

    #[test]
    fn test_parse_zero_at_excluded_lower_bound() {
        let ticker = Ticker::new(Asset::BTC, Currency::USDT);
        assert_eq!(Price::parse("0", ticker), Err(TypeParseError::NonPositive));
    }
}
