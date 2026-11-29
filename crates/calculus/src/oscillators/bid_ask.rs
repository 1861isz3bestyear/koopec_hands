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
