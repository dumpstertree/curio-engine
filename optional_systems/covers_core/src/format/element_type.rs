/// What a layer is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ElementType {
    Strand,
    Card,
    Chip,
    Model,
}

impl ElementType {
    pub const ALL: [ElementType; 4] = [ElementType::Strand, ElementType::Card, ElementType::Chip, ElementType::Model];

    pub fn name(self) -> &'static str {
        match self {
            ElementType::Strand => "strand",
            ElementType::Card => "card",
            ElementType::Chip => "chip",
            ElementType::Model => "model",
        }
    }

    pub fn parse(name: &str) -> Option<ElementType> {
        ElementType::ALL
            .into_iter()
            .find(|x| x.name() == name.trim())
    }

    /// What it makes, for the editor's menus.
    pub fn help(self) -> &'static str {
        match self {
            ElementType::Strand => "A thin blade that bends: long or short, straight or curled",
            ElementType::Card => "A flat cut-out picture, lying or standing",
            ElementType::Chip => "A small flat or thick piece lying loose",
            ElementType::Model => "Your own small .glb files",
        }
    }
}
