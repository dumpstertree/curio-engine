/// The piece a point lies on, joint and all.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Piece {
    /// Its column and row in the pattern.
    pub id: [i64; 2],
    /// Its middle on the sheet.
    pub middle: [f32; 2],
    /// The point from its middle, along its own length and width.
    pub local: [f32; 2],
    /// Half its length and width, up to the joints.
    pub half: [f32; 2],
    /// Metres in from its nearest edge; less than 0 in the joint.
    pub edge: f32,
    /// Metres in from the nearer of its other two edges.
    pub other_edge: f32,
    /// The way to the nearest edge on the sheet, one long.
    pub out: [f32; 2],
    /// Whether that is an edge the light catches.
    pub lit: bool,
}
