mod bid_ask;
pub use bid_ask;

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
