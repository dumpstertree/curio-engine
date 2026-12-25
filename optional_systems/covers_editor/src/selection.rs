/// What the inspector shows: a layer or a field, by its place in the list, or one group of the cover's own fields.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Selection {
    Layer(usize),
    Field(usize),
    Cover(&'static str),
}

impl Default for Selection {
    fn default() -> Selection {
        Selection::Cover("Cover")
    }
}

impl Selection {
    pub fn layer(self) -> Option<usize> {
        match self {
            Selection::Layer(i) => Some(i),
            _ => None,
        }
    }

    pub fn field(self) -> Option<usize> {
        match self {
            Selection::Field(i) => Some(i),
            _ => None,
        }
    }
}
