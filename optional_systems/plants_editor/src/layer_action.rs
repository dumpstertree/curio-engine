use plants_core::LayerType;

/// Something done to a layer in the layers panel, applied after the panel is drawn. Layers go by their place in the tree.
#[derive(Debug, Clone, PartialEq)]
pub enum LayerAction {
    Select(Vec<usize>),
    Toggle(Vec<usize>),
    StartRename(Vec<usize>),
    Rename(Vec<usize>, String),
    Delete(Vec<usize>),
    Duplicate(Vec<usize>),
    Copy(Vec<usize>),
    /// Into the layer, or at the top.
    Paste(Option<Vec<usize>>),
    Add(Option<Vec<usize>>, LayerType),
    /// Onto a new parent, or to the top.
    Move(Vec<usize>, Option<Vec<usize>>),
    Up(Vec<usize>),
    Down(Vec<usize>),
    Alone(Vec<usize>),
}
