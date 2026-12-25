use crate::PileVertex;
use design_core::maths::{UP, V3, add, rotate};

/// A pile's triangles. Three `indices` make one, counter-clockwise from its front.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PileMesh {
    pub vertices: Vec<PileVertex>,
    pub indices: Vec<u32>,
}

impl PileMesh {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Adds one triangle with corners of its own.
    pub fn push(&mut self, corners: [PileVertex; 3]) {
        let first = self.vertices.len() as u32;
        self.vertices.extend(corners);
        self.indices.extend([first, first + 1, first + 2]);
    }

    /// Adds `other`, turned `degrees` round the upright and moved to `position`. `placed` pieces are here already, so
    /// the numbers of `other`'s come after them. Both must be coloured from one palette.
    pub fn merge(&mut self, other: &PileMesh, position: V3, degrees: f32, placed: u32) {
        let first = self.vertices.len() as u32;
        self.vertices
            .extend(other.vertices.iter().map(|v| PileVertex {
                position: add(rotate(v.position, UP, degrees), position),
                normal: rotate(v.normal, UP, degrees),
                piece: v.piece.saturating_add(placed),
                ..*v
            }));
        self.indices.extend(other.indices.iter().map(|x| x + first));
    }
}
