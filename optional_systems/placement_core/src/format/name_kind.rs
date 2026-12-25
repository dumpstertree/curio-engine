/// What a name in a file is the name of. The names themselves are the game's and the designer's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameKind {
    Rule,
    Map,
    Area,
    Gathered,
    Thing,
    Shape,
    Tag,
    Trace,
}

impl NameKind {
    pub fn word(self) -> &'static str {
        match self {
            NameKind::Rule => "rule",
            NameKind::Map => "map",
            NameKind::Area => "area",
            NameKind::Gathered => "gathered piece",
            NameKind::Thing => "thing",
            NameKind::Shape => "shape",
            NameKind::Tag => "tag",
            NameKind::Trace => "trace",
        }
    }
}
