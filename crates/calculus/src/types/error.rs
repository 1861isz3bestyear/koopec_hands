use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeParseError {
    NonPositive,
    Negative,
    InvalidDecimal,
    TooPrecise,
}
impl fmt::Display for TypeParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for TypeParseError {}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticError {
    UnitMismatch,
    Overflow,
    InsufficientAmount,
    InvalidQuantity,
}
impl fmt::Display for ArithmeticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for ArithmeticError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fmt_negative_parse_error() {
        assert_eq!(TypeParseError::Negative.to_string(), "Negative");
    }

    #[test]
    fn test_fmt_overflow_arithmetic_error() {
        assert_eq!(ArithmeticError::Overflow.to_string(), "Overflow");
    }
}
