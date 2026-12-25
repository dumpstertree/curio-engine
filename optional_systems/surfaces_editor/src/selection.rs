/// What the inspector shows: a layer by its place in the file, or one of the parts under them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Selection {
    Layer(usize),
    #[default]
    Pattern,
    Base,
    Surface,
}

impl Selection {
    pub fn layer(self) -> Option<usize> {
        match self {
            Selection::Layer(i) => Some(i),
            _ => None,
        }
    }
}
