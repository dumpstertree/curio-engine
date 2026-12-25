/// What a piece is made as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShapeType {
    Stone,
    Block,
    Rod,
    Disc,
    Parts,
    Model,
}

impl ShapeType {
    pub const ALL: [ShapeType; 6] = [ShapeType::Stone, ShapeType::Block, ShapeType::Rod, ShapeType::Disc, ShapeType::Parts, ShapeType::Model];

    pub fn name(self) -> &'static str {
        match self {
            ShapeType::Stone => "stone",
            ShapeType::Block => "block",
            ShapeType::Rod => "rod",
            ShapeType::Disc => "disc",
            ShapeType::Parts => "parts",
            ShapeType::Model => "model",
        }
    }

    pub fn parse(name: &str) -> Option<ShapeType> {
        ShapeType::ALL.into_iter().find(|x| x.name() == name.trim())
    }

    /// A shape that a part of a `parts` piece can have.
    pub fn is_simple(self) -> bool {
        !matches!(self, ShapeType::Parts | ShapeType::Model)
    }

    /// What it makes, for the editor's menus.
    pub fn help(self) -> &'static str {
        match self {
            ShapeType::Stone => "A lumpy boulder or chip",
            ShapeType::Block => "A box with worn corners",
            ShapeType::Rod => "A bar, thick or thin, round or flat",
            ShapeType::Disc => "A round plate, thick or thin, flat or dished",
            ShapeType::Parts => "A thing made of the simple shapes",
            ShapeType::Model => "Your own .glb files",
        }
    }
}
