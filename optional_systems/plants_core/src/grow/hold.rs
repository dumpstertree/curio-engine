/// How the wind moves something by what it grows on, so that bark, twigs and leaves that touch move as one.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hold {
    /// How far its parent swings where it grows, from 0 to 1.
    pub swing: f32,
    /// The first branch out from the trunk it is on, by key: everything on one keeps its time. None on the trunk.
    pub bough: Option<u64>,
    /// Whether it leans with the whole plant: roots and what clings to a wall do not.
    pub leans: bool,
}
