/// What a layer does to the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayerType {
    Missing,
    Crack,
    Chip,
    Stain,
    Run,
    Growth,
    Dust,
    Worn,
    Mark,
}

impl LayerType {
    pub const ALL: [LayerType; 9] = [LayerType::Missing, LayerType::Crack, LayerType::Chip, LayerType::Stain, LayerType::Run, LayerType::Growth, LayerType::Dust, LayerType::Worn, LayerType::Mark];

    pub fn name(self) -> &'static str {
        match self {
            LayerType::Missing => "missing",
            LayerType::Crack => "crack",
            LayerType::Chip => "chip",
            LayerType::Stain => "stain",
            LayerType::Run => "run",
            LayerType::Growth => "growth",
            LayerType::Dust => "dust",
            LayerType::Worn => "worn",
            LayerType::Mark => "mark",
        }
    }

    pub fn parse(name: &str) -> Option<LayerType> {
        LayerType::ALL.into_iter().find(|x| x.name() == name.trim())
    }

    /// What it does, for the editor's menus.
    pub fn help(self) -> &'static str {
        match self {
            LayerType::Missing => "Pieces gone, in patches or singly, showing the base",
            LayerType::Crack => "Lines that wander and fork",
            LayerType::Chip => "Broken edges and corners",
            LayerType::Stain => "Soft patches",
            LayerType::Run => "Streaks down from an edge, or up or down from chosen spots",
            LayerType::Growth => "Patches with a broken edge, in clumps of a few tones",
            LayerType::Dust => "What gathers in corners and joints",
            LayerType::Worn => "Smoother and paler where it is walked on or touched",
            LayerType::Mark => "A picture of yours, put in chosen spots",
        }
    }

    /// Whether it goes with the piece it is on: where that is missing, so is this.
    pub fn is_on_pieces(self) -> bool {
        matches!(self, LayerType::Crack | LayerType::Chip | LayerType::Worn | LayerType::Mark)
    }
}
