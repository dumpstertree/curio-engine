/// Something that takes up room: its place and its spacing. Later things keep away from it.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    pub at: [f32; 2],
    pub spacing: f32,
    pub thing: String,
}
