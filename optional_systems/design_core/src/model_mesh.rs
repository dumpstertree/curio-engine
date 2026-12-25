use crate::{ModelVertex, Picture};

/// One of the artist's own models as plain data, for a design to use many of. Its own normals are not needed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelMesh {
    pub vertices: Vec<ModelVertex>,
    /// Three corners, counter-clockwise from the front, and which of `pictures` it is drawn with.
    pub triangles: Vec<([u32; 3], u16)>,
    /// One pixel is a plain colour.
    pub pictures: Vec<Picture>,
}

impl ModelMesh {
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }
}
