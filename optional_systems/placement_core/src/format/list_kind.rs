use crate::NameKind;

/// The lists a `.placement` file is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListKind {
    Rules,
    Maps,
    Areas,
    Gathered,
    /// Preview settings of things, by the thing's name.
    Looks,
}

impl ListKind {
    pub const ALL: [ListKind; 5] = [ListKind::Rules, ListKind::Maps, ListKind::Areas, ListKind::Gathered, ListKind::Looks];

    /// What the ids in the list are the names of.
    pub fn names(self) -> NameKind {
        match self {
            ListKind::Rules => NameKind::Rule,
            ListKind::Maps => NameKind::Map,
            ListKind::Areas => NameKind::Area,
            ListKind::Gathered => NameKind::Gathered,
            ListKind::Looks => NameKind::Thing,
        }
    }

    /// Its name in the file.
    pub fn key(self) -> &'static str {
        match self {
            ListKind::Rules => "rules",
            ListKind::Maps => "maps",
            ListKind::Areas => "areas",
            ListKind::Gathered => "gathered",
            ListKind::Looks => "things",
        }
    }
}
