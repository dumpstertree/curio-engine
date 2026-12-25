use crate::{Picture, SheetVertex};

/// One picture and the mesh that shows it. Three `indices` make a triangle, counter-clockwise from its front.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    pub picture: Picture,
    pub vertices: Vec<SheetVertex>,
    pub indices: Vec<u32>,
}
