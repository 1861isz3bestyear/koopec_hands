use super::OscillatorError;
use crate::types::Price;
use rust_decimal::prelude::ToPrimitive;

#[derive(Debug, Clone, Copy)]
pub struct BookLevel {
    pub price: Price,
    pub quantity: f64,
}

fn side_notional(levels: &[BookLevel]) -> Result<f64, OscillatorError> {
    levels.iter().try_fold(0.0_f64, |total, level| {
        if !level.quantity.is_finite() || level.quantity < 0.0 {
            return Err(OscillatorError::Arithmetic);
        }
        let price = level
            .price
            .value()
            .to_f64()
            .ok_or(OscillatorError::Arithmetic)?;
        let next_total = total + price * level.quantity;
        if next_total.is_finite() {
            Ok(next_total)
        } else {
            Err(OscillatorError::Arithmetic)
        }
    })
}

pub fn book_rate(bids: &[BookLevel], asks: &[BookLevel]) -> Result<Option<f64>, OscillatorError> {
    if bids.is_empty() || asks.is_empty() {
        return Ok(None);
    }
    let bid = side_notional(bids)?;
    let ask = side_notional(asks)?;
    let total = bid + ask;
    if !total.is_finite() || total <= 0.0 {
        return Err(OscillatorError::Arithmetic);
    }

    Ok(Some((bid / total) * 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Asset, Currency, Ticker};

    fn level(price: &str, quantity: f64) -> BookLevel {
        BookLevel {
            price: Price::parse(price, Ticker::new(Asset::BTC, Currency::USDT)).unwrap(),
            quantity,
        }
    }

    #[test]
    fn test_book_rate_unequally_priced_levels() {
        let bids = [level("80", 1.0), level("100", 1.0)];
        let asks = [level("120", 1.0)];
        assert_eq!(book_rate(&bids, &asks).unwrap(), Some(60.0));
        assert_eq!(book_rate(&asks, &bids).unwrap(), Some(40.0));
    }

    #[test]
    fn test_book_rate_empty_bid_side() {
        let positive = [level("1", 1.0)];
        assert_eq!(book_rate(&[], &positive).unwrap(), None);
    }

    #[test]
    fn test_book_rate_empty_ask_side() {
        let positive = [level("1", 1.0)];
        assert_eq!(book_rate(&positive, &[]).unwrap(), None);
    }

    #[test]
    fn test_book_rate_zero_bid_depth() {
        let positive = [level("1", 1.0)];
        let zero = [level("1", 0.0)];
        assert_eq!(book_rate(&zero, &positive).unwrap(), Some(0.0));
    }

    #[test]
    fn test_book_rate_zero_ask_depth() {
        let positive = [level("1", 1.0)];
        let zero = [level("1", 0.0)];
        assert_eq!(book_rate(&positive, &zero).unwrap(), Some(100.0));
    }

    #[test]
    fn test_book_rate_zero_depth_on_both_sides() {
        let zero = [level("1", 0.0)];
        assert!(book_rate(&zero, &zero).is_err());
    }

    #[test]
    fn test_book_rate_negative_ask_size() {
        assert!(book_rate(&[level("1", 1.0)], &[level("1", -1.0)]).is_err());
    }

    #[test]
    fn test_book_rate_nonfinite_ask_size() {
        for size in [f64::INFINITY, f64::NAN] {
            assert!(book_rate(&[level("1", 1.0)], &[level("1", size)]).is_err());
        }
    }

    #[test]
    fn test_book_rate_level_notional_twice_f64_max() {
        let normal = [level("1", 1.0)];
        assert!(book_rate(&[level("2", f64::MAX)], &normal).is_err());
    }

    #[test]
    fn test_book_rate_one_side_sum_twice_f64_max() {
        let normal = [level("1", 1.0)];
        let max = level("1", f64::MAX);
        assert!(book_rate(&[max, max], &normal).is_err());
    }

    #[test]
    fn test_book_rate_combined_sum_twice_f64_max() {
        let max = level("1", f64::MAX);
        assert!(book_rate(&[max], &[max]).is_err());
    }
}
