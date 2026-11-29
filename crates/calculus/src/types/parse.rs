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
    fn test_parse_decimal_scale_8_at_limit() {
        assert_eq!(parse_decimal("0.00000001", false), Ok(Decimal::new(1, 8)));
    }

    #[test]
    fn test_parse_decimal_scale_9_above_limit() {
        assert_eq!(
            parse_decimal("0.000000001", false),
            Err(TypeParseError::TooPrecise)
        );
    }

    #[test]
    fn test_parse_decimal_zero_allowed() {
        assert_eq!(parse_decimal("0", true), Ok(Decimal::ZERO));
    }

    #[test]
    fn test_parse_decimal_zero_for_positive_amount() {
        assert_eq!(parse_decimal("0", false), Err(TypeParseError::NonPositive));
    }

    #[test]
    fn test_parse_decimal_signed_zero() {
        assert_eq!(parse_decimal("-0.0", true), Err(TypeParseError::Negative));
    }

    #[test]
    fn test_parse_decimal_negative_amount() {
        assert_eq!(parse_decimal("-1", true), Err(TypeParseError::Negative));
    }

    #[test]
    fn test_parse_decimal_nonnumeric_text() {
        assert_eq!(
            parse_decimal("abc", true),
            Err(TypeParseError::InvalidDecimal)
        );
    }

    #[test]
    fn test_parse_decimal_trailing_zero_scale_7_below_limit() {
        assert_eq!(parse_decimal("1.0000000", false), Ok(Decimal::ONE));
    }

    #[test]
    fn test_parse_decimal_trailing_zero_scale_8_at_limit() {
        assert_eq!(parse_decimal("1.00000000", false), Ok(Decimal::ONE));
    }

    #[test]
    fn test_parse_decimal_trailing_zero_scale_9_above_limit() {
        assert_eq!(
            parse_decimal("1.000000000", false),
            Err(TypeParseError::TooPrecise)
        );
    }
}
