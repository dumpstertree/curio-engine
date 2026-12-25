use crate::ElementType;

/// Whose field it is: the cover's own, one of its patterns' (`fields` in the file), or a layer's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Cover,
    Pattern,
    Layer(ElementType),
}

impl Owner {
    /// Every owner a field can have.
    pub fn all() -> Vec<Owner> {
        let mut out = vec![Owner::Cover, Owner::Pattern];
        out.extend(ElementType::ALL.map(Owner::Layer));
        out
    }

    /// Its bit in `Field::applies`.
    pub const fn bit(self) -> u16 {
        match self {
            Owner::Cover => 1 << 15,
            Owner::Pattern => 1 << 14,
            Owner::Layer(element) => 1 << element as u16,
        }
    }

    /// As in `a strand layer`.
    pub fn title(self) -> String {
        match self {
            Owner::Cover => "a cover".to_string(),
            Owner::Pattern => "a field".to_string(),
            Owner::Layer(element) => format!("a {} layer", element.name()),
        }
    }
}
