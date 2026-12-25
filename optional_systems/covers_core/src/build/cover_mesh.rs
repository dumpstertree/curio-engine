use crate::{Cost, CoverVertex};

/// One tile of a cover at one step of distance. Three `indices` make a triangle, counter-clockwise from its front.
/// A sheet is here once and seen from both sides, so it has to be drawn without leaving out backs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoverMesh {
    pub vertices: Vec<CoverVertex>,
    pub indices: Vec<u32>,
    /// What each layer of the file costs here.
    pub layers: Vec<Cost>,
}

impl CoverMesh {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn cost(&self) -> Cost {
        let mut out = Cost::default();
        self.layers.iter().for_each(|x| out += *x);
        out
    }
}
