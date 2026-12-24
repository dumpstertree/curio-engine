/// What a layer grows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayerType {
    Trunk,
    Branch,
    Root,
    Leaf,
    Cluster,
    Frond,
    Bloom,
    Climber,
    Mesh,
}

impl LayerType {
    pub const ALL: [LayerType; 9] = [LayerType::Trunk, LayerType::Branch, LayerType::Root, LayerType::Leaf, LayerType::Cluster, LayerType::Frond, LayerType::Bloom, LayerType::Climber, LayerType::Mesh];

    pub fn name(self) -> &'static str {
        match self {
            LayerType::Trunk => "trunk",
            LayerType::Branch => "branch",
            LayerType::Root => "root",
            LayerType::Leaf => "leaf",
            LayerType::Cluster => "cluster",
            LayerType::Frond => "frond",
            LayerType::Bloom => "bloom",
            LayerType::Climber => "climber",
            LayerType::Mesh => "mesh",
        }
    }

    pub fn parse(name: &str) -> Option<LayerType> {
        LayerType::ALL.into_iter().find(|x| x.name() == name.trim())
    }

    /// Its bit in `Field::applies`.
    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }

    /// Grows a stem that others can grow from.
    pub fn is_stem(self) -> bool {
        matches!(self, LayerType::Trunk | LayerType::Branch | LayerType::Root | LayerType::Frond | LayerType::Climber)
    }

    /// Grows from the ground, with no parent.
    pub fn is_ground(self) -> bool {
        matches!(self, LayerType::Trunk | LayerType::Climber)
    }
}
