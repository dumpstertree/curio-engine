/// What of a place the view shows the surface on.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum StandOn {
    #[default]
    Room,
    Floor,
    Wall,
    Column,
    /// A `.glb` of the project that looks along +z, which the layers lie over.
    Mesh(String),
}

impl StandOn {
    pub const PLAIN: [StandOn; 4] = [StandOn::Room, StandOn::Floor, StandOn::Wall, StandOn::Column];

    pub fn name(&self) -> &str {
        match self {
            StandOn::Room => "Floor and walls",
            StandOn::Floor => "Floor",
            StandOn::Wall => "Wall",
            StandOn::Column => "Column",
            StandOn::Mesh(name) => name,
        }
    }
}
