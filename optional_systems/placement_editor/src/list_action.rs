use placement_core::{ListKind, MapType};

/// Something done to a rule, map, area, gathered piece or thing in the lists, applied after they are drawn. By id.
#[derive(Debug, Clone, PartialEq)]
pub enum ListAction {
    Select(ListKind, String),
    Toggle(String),
    StartRename(ListKind, String),
    Rename(ListKind, String, String),
    /// Asks first when something uses it.
    Delete(ListKind, String),
    DeleteAnyway(ListKind, String),
    KeepIt,
    Duplicate(ListKind, String),
    Copy(ListKind, String),
    Paste,
    AddRule,
    AddMap(MapType),
    AddArea,
    AddGathered,
    /// Puts the first before the second, or at the end.
    Move(ListKind, String, Option<String>),
    Up(ListKind, String),
    Down(ListKind, String),
    Alone(String),
}
