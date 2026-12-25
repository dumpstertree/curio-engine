/// How a layer treats the pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Follows {
    /// It runs over them all.
    #[default]
    None,
    /// It keeps inside one.
    Piece,
    /// It keeps to the gaps and what is next to them.
    Joints,
    /// It keeps to the pieces' edges.
    Edges,
}

impl Follows {
    pub const ALL: [Follows; 4] = [Follows::None, Follows::Piece, Follows::Joints, Follows::Edges];

    /// As the format names it.
    pub fn name(self) -> &'static str {
        crate::FOLLOWS[self as usize]
    }

    pub fn parse(name: &str) -> Follows {
        Follows::ALL
            .into_iter()
            .find(|x| x.name() == name)
            .unwrap_or_default()
    }
}
