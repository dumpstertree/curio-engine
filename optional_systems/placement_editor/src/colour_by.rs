/// What the placed things are coloured by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourBy {
    Rule,
    Thing,
    Fit,
}

impl ColourBy {
    pub const ALL: [ColourBy; 3] = [ColourBy::Rule, ColourBy::Thing, ColourBy::Fit];

    pub fn name(self) -> &'static str {
        match self {
            ColourBy::Rule => "rule",
            ColourBy::Thing => "thing",
            ColourBy::Fit => "how well it suits",
        }
    }
}
