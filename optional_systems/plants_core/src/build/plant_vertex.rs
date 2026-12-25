/// A corner of a grown mesh, in the plant's own space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlantVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Into the plant's picture.
    pub uv: [f32; 2],
    /// How far wind moves it: its lean with the whole plant, its swing with its branch, its tremble, which is metres from its
    /// leaf's foot times `flutter`, and the time its branch keeps, all from 0 to 1. The plant leans about its origin.
    pub wind: [f32; 4],
    /// How deep inside the crown it is, from 0 to 1.
    pub inner: f32,
    /// Which layer, parents first, made it.
    pub layer: u16,
}
