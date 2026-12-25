/// Why a piece was left out of a pile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    TooHigh,
    NoRoom,
    KeptClear,
    NothingHolds,
}

impl Why {
    pub const ALL: [Why; 4] = [Why::TooHigh, Why::NoRoom, Why::KeptClear, Why::NothingHolds];

    /// As the editor says it.
    pub fn text(self) -> &'static str {
        match self {
            Why::TooHigh => "it would have risen above the heap: raise its height, widen it, or use fewer or smaller pieces",
            Why::NoRoom => "a wall or the edge of its room was in the way",
            Why::KeptClear => "something it must keep clear of was in the way",
            Why::NothingHolds => "nothing held it up: let it overlap or sink more",
        }
    }
}
