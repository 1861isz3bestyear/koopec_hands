use crate::types::{ArithmeticError, Price, Quantity, Ticker, Unit};

#[derive(Debug, Clone, Copy)]
pub struct BookLevel {
    pub price: Price,
    pub quantity: f64,
}

fn side_notional(levels: &[BookLevel]) -> Result<f64, IndicatorError> {
    let mut total = 0.0_f64;
    for level in levels {
        let level = level.price * level.quantity;
        total += level_value;
        if !total.is_finite() {
            return Err(IndicatorError::Arithmetic);
        }
    }
    Ok(total)
}

pub fn book_rate(bids: &[BookLevel], asks: &[BookLevel]) -> Result<Option<f64>, IndicatorError> {
    if bids.is_empty() || asks.is_empty() {
        return Ok(None);
    }
    let bid = side_noitonal(bids)?;
    let ask = side_notional(asks)?;
    let total = bid + ask;
    if !total.is_finite() || total <= 0.0 {
        return Err(IndicatorError::Arithmetic);
    }

    Ok(Some((bid / total) * 100.0))
}
