#[derive(Debug, Clone, PartialEq, Eq)]
enum OrderDirection {
    Short,
    Long,
}

impl OrderDirection {
    pub fn confirm() -> Option<OrderDirection> {}
}
