/// A corner of a grown mesh, in the plant's own space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlantVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Into the plant's picture.
    pub uv: [f32; 2],
    /// How far wind moves it: the whole plant's lean, its branch, its leaf's flutter, and a phase from 0 to 1.
    pub wind: [f32; 4],
    /// Which layer, parents first, made it.
    pub layer: u16,
}
