use surfaces_core::Look;

/// How the 3D view draws the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Lit,
    Plain,
    Pieces,
    Broken,
    Height,
}

impl ViewMode {
    pub const ALL: [ViewMode; 5] = [ViewMode::Lit, ViewMode::Plain, ViewMode::Pieces, ViewMode::Broken, ViewMode::Height];

    pub fn name(self) -> &'static str {
        match self {
            ViewMode::Lit => "Lit",
            ViewMode::Plain => "Colours without light",
            ViewMode::Pieces => "Its pieces",
            ViewMode::Broken => "How broken it is",
            ViewMode::Height => "How high it is",
        }
    }

    pub fn look(self) -> Look {
        match self {
            ViewMode::Lit | ViewMode::Plain => Look::Real,
            ViewMode::Pieces => Look::Pieces,
            ViewMode::Broken => Look::Broken,
            ViewMode::Height => Look::Height,
        }
    }
}
