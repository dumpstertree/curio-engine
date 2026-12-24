/// What the inspector shows: a layer, by its place in the tree, or one group of the plant's own fields.
#[derive(Debug, Clone, PartialEq)]
pub enum Selection {
    Layer(Vec<usize>),
    Plant(&'static str),
}

impl Default for Selection {
    fn default() -> Selection {
        Selection::Plant("Plant")
    }
}
