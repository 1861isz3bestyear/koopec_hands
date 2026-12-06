#[derive(Debug, Clone, PartialEq, Eq)]
enum ConfirmState {
    Binary(bool),
    Trenary(Trenary),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trenary {
    Long,
    Short,
    None,
}
