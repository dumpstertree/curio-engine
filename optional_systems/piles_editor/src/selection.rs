/// What the inspector shows: a piece, by its place in the list, a part of one, or one group of the pile's own fields.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Selection {
    Piece(usize),
    Part(usize, usize),
    Pile(&'static str),
}

impl Default for Selection {
    fn default() -> Selection {
        Selection::Pile("Heap")
    }
}

impl Selection {
    pub fn piece(self) -> Option<usize> {
        match self {
            Selection::Piece(i) | Selection::Part(i, _) => Some(i),
            Selection::Pile(_) => None,
        }
    }

    pub fn part(self) -> Option<usize> {
        match self {
            Selection::Part(_, i) => Some(i),
            _ => None,
        }
    }
}
