use super::TypeParseError;
use rust_decimal::Decimal;
pub const MAX_SCALE: u32 = 8;
pub fn parse_decimal(text: &str, allow_zero: bool) -> Result<Decimal, TypeParseError> {
    let value = Decimal::from_str_exact(text).map_err(|_| TypeParseError::InvalidDecimal)?;
    if text.starts_with('-') || value.is_sign_negative() {
        return Err(TypeParseError::Negative);
    }
    if !allow_zero && value.is_zero() {
        return Err(TypeParseError::NonPositive);
    }
    if value.scale() > MAX_SCALE {
        return Err(TypeParseError::TooPrecise);
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_the_eight_decimal_place_limit() {
        assert_eq!(parse_decimal("0.00000001", false), Ok(Decimal::new(1, 8)));
        assert_eq!(
            parse_decimal("0.000000001", false),
            Err(TypeParseError::TooPrecise)
        );
    }

    #[test]
    fn allows_unsigned_zero_only_when_requested() {
        assert_eq!(parse_decimal("0", true), Ok(Decimal::ZERO));
        assert_eq!(parse_decimal("0", false), Err(TypeParseError::NonPositive));
        assert_eq!(parse_decimal("-0.0", true), Err(TypeParseError::Negative));
    }

    #[test]
    fn rejects_negative_and_malformed_amounts() {
        assert_eq!(parse_decimal("-1", true), Err(TypeParseError::Negative));
        assert_eq!(
            parse_decimal("abc", true),
            Err(TypeParseError::InvalidDecimal)
        );
    }
}
