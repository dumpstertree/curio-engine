/// How the 3D view draws the plant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Lit,
    Plain,
    Wireframe,
    LeafShading,
    Wind,
    Layers,
}

impl ViewMode {
    pub const ALL: [ViewMode; 6] = [ViewMode::Lit, ViewMode::Plain, ViewMode::Wireframe, ViewMode::LeafShading, ViewMode::Wind, ViewMode::Layers];

    pub fn name(self) -> &'static str {
        match self {
            ViewMode::Lit => "Lit",
            ViewMode::Plain => "Plain shape",
            ViewMode::Wireframe => "Wireframe",
            ViewMode::LeafShading => "Leaf shading",
            ViewMode::Wind => "Wind weights",
            ViewMode::Layers => "Colour by layer",
        }
    }
}
