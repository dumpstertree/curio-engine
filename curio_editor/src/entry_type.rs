use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub enum EntryType {
    Asset(String),
    Float,
    Int,
    Bool,
    Vector2,
    Vector3,
    Vector4,
}
