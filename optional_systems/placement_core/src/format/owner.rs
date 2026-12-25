use crate::MapType;

/// What a piece of a file is, which decides the fields it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Owner {
    Map(MapType),
    Rule,
    Area,
    Gathered,
    /// How a thing is drawn in the editor's preview.
    Look,
}

impl Owner {
    pub const fn bit(self) -> u16 {
        match self {
            Owner::Map(x) => 1 << x as u16,
            Owner::Rule => 1 << 8,
            Owner::Area => 1 << 9,
            Owner::Gathered => 1 << 10,
            Owner::Look => 1 << 11,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Owner::Map(x) => x.name(),
            Owner::Rule => "rule",
            Owner::Area => "area",
            Owner::Gathered => "gathered",
            Owner::Look => "thing",
        }
    }
}
