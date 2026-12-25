/// How the 3D view draws the pile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Lit,
    Plain,
    Wireframe,
    Pieces,
    Holds,
}

impl ViewMode {
    pub const ALL: [ViewMode; 5] = [ViewMode::Lit, ViewMode::Plain, ViewMode::Wireframe, ViewMode::Pieces, ViewMode::Holds];

    pub fn name(self) -> &'static str {
        match self {
            ViewMode::Lit => "Lit",
            ViewMode::Plain => "Plain shape",
            ViewMode::Wireframe => "Wireframe",
            ViewMode::Pieces => "Colour by piece",
            ViewMode::Holds => "What holds what",
        }
    }
}
