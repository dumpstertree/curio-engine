use crate::LayerType;

/// Whose field it is: the surface's own, its base's, its pattern's, or a layer's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Surface,
    Base,
    Pattern,
    Layer(LayerType),
}

impl Owner {
    /// Every owner a field can have.
    pub fn all() -> Vec<Owner> {
        let mut out = vec![Owner::Surface, Owner::Base, Owner::Pattern];
        out.extend(LayerType::ALL.map(Owner::Layer));
        out
    }

    /// Its bit in `Field::applies`.
    pub const fn bit(self) -> u16 {
        match self {
            Owner::Surface => 1 << 15,
            Owner::Base => 1 << 14,
            Owner::Pattern => 1 << 13,
            Owner::Layer(x) => 1 << x as u16,
        }
    }

    /// As in `a crack layer`.
    pub fn title(self) -> String {
        match self {
            Owner::Surface => "a surface".to_string(),
            Owner::Base => "the base".to_string(),
            Owner::Pattern => "the pattern".to_string(),
            Owner::Layer(x) => format!("a {} layer", x.name()),
        }
    }
}
