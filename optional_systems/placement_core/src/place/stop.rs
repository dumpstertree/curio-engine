/// The first thing that stopped a rule at a spot, in the order they are asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stop {
    /// Nothing may stand there.
    Closed,
    /// The rule goes along a line that does not pass there.
    OffLine,
    Tags,
    Area,
    Needs,
    /// It was good, but its roll was not.
    Chance,
    /// The rule had placed the most it may.
    Max,
    Clearance,
    Spacing,
    Apart,
    /// Nothing: something was placed.
    Placed,
}

impl Stop {
    pub const ALL: [Stop; 11] = [Stop::Closed, Stop::OffLine, Stop::Tags, Stop::Area, Stop::Needs, Stop::Chance, Stop::Max, Stop::Clearance, Stop::Spacing, Stop::Apart, Stop::Placed];

    pub fn name(self) -> &'static str {
        match self {
            Stop::Closed => "not open",
            Stop::OffLine => "not on the line",
            Stop::Tags => "tags",
            Stop::Area => "area",
            Stop::Needs => "needs",
            Stop::Chance => "chance",
            Stop::Max => "max reached",
            Stop::Clearance => "clearance",
            Stop::Spacing => "too close",
            Stop::Apart => "too close to its own",
            Stop::Placed => "placed",
        }
    }
}
