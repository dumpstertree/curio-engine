/// What a wall meets at one end of a face.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum End {
    /// Another face, straight on.
    #[default]
    Runs,
    /// An inside corner: another wall comes out of it toward the front.
    Corner,
    /// An outside corner: the wall goes on round it, away from the front.
    Turns,
    /// Nothing, as at a doorway.
    Open,
}
