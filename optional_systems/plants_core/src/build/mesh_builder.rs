use crate::grow::maths::{V3, cross, dot, sub};
use crate::{GrownMesh, PlantVertex};

/// Gathers triangles into a `GrownMesh`, turning each to face the way it is meant to.
#[derive(Debug, Clone, Default)]
pub struct MeshBuilder {
    pub mesh: GrownMesh,
}

impl MeshBuilder {
    pub fn new(cutout: bool) -> MeshBuilder {
        MeshBuilder { mesh: GrownMesh { cutout, ..Default::default() } }
    }

    pub fn vertex(&mut self, position: V3, normal: V3, uv: [f32; 2], wind: [f32; 4], inner: f32, layer: u16) -> u32 {
        self.mesh
            .vertices
            .push(PlantVertex { position, normal, uv, wind, inner, layer });
        (self.mesh.vertices.len() - 1) as u32
    }

    /// A triangle whose front faces `facing`.
    pub fn triangle(&mut self, a: u32, b: u32, c: u32, facing: V3) {
        let p = |i: u32| self.mesh.vertices[i as usize].position;
        let n = cross(sub(p(b), p(a)), sub(p(c), p(a)));
        if dot(n, facing) >= 0.0 { self.mesh.indices.extend([a, b, c]) } else { self.mesh.indices.extend([a, c, b]) }
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32, facing: V3) {
        self.triangle(a, b, c, facing);
        self.triangle(a, c, d, facing);
    }

    pub fn finish(self) -> GrownMesh {
        self.mesh
    }
}
