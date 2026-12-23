/// An object in a running game, as a host names it: the instance it shows it under and `ObjectState::id`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EditTarget {
    pub instance: String,
    pub object: String,
}
