/// A corner of a `Sheet`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SheetVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Into the sheet's picture.
    pub uv: [f32; 2],
}
