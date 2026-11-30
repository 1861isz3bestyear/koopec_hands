mod bid_ask;
pub use bid_ask::{BookLevel, book_rate};

#[derive(Debug, Clone, Copy)]
pub enum OscillatorError {
    Arithmetic,
}

pub mod five_minute;
