mod bid_ask;
pub use bid_ask::{BookLevel, book_rate};

#[derive(Debug, Clone, Copy)]
pub enum OscillatorError {
    Arithmetic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Confirm {
    Directional(DirectionalKind),
    Bool(BoolKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DirectionalKind {
    Long,
    Short,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoolKind {
    Confirmed,
    Unconfirmed,
}
pub mod five_minute;
