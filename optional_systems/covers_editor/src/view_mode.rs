/// How the 3D view draws the cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Lit,
    Layers,
    Distance,
    Thickness,
    Ground,
}

impl ViewMode {
    pub const ALL: [ViewMode; 5] = [ViewMode::Lit, ViewMode::Layers, ViewMode::Distance, ViewMode::Thickness, ViewMode::Ground];

    pub fn name(self) -> &'static str {
        match self {
            ViewMode::Lit => "Lit",
            ViewMode::Layers => "Colour by layer",
            ViewMode::Distance => "Near, middle, far",
            ViewMode::Thickness => "How thick it is",
            ViewMode::Ground => "The ground alone",
        }
    }
}
