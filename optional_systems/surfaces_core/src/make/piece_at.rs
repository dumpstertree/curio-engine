/// The piece at a place, whether it is still there or not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceAt {
    /// A number of its own.
    pub key: u64,
    /// Its middle, in the world.
    pub middle: [f32; 3],
    /// Its length and width, without the joints.
    pub size: [f32; 2],
    /// Metres in from its nearest edge; less than 0 in the joint.
    pub edge: f32,
}
