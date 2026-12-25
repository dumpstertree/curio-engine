/// A triangle of a `Solid`, counter-clockwise from outside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub corners: [u32; 3],
    /// Which part of a `parts` piece made it, or `NO_PART`.
    pub part: u16,
    pub smooth: bool,
    /// A model's own picture, by its number.
    pub picture: Option<u16>,
}

pub const NO_PART: u16 = u16::MAX;
