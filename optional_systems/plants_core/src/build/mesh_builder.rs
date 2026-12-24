use crate::grow::maths::{V3, cross, dot, mul, sub};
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

    pub fn vertex(&mut self, position: V3, normal: V3, uv: [f32; 2], wind: [f32; 4], layer: u16) -> u32 {
        self.mesh
            .vertices
            .push(PlantVertex { position, normal, uv, wind, layer });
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

    /// The triangles from `first` on again, facing the other way, for a leaf seen from behind.
    pub fn back_of(&mut self, first_vertex: usize, first_index: usize) {
        let count = self.mesh.vertices.len() - first_vertex;
        for i in 0..count {
            let mut v = self.mesh.vertices[first_vertex + i];
            v.normal = mul(v.normal, -1.0);
            self.mesh.vertices.push(v);
        }
        let shift = count as u32;
        let back: Vec<u32> = self.mesh.indices[first_index..]
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|t| [t[0] + shift, t[2] + shift, t[1] + shift])
            .collect();
        self.mesh.indices.extend(back);
    }

    pub fn finish(self) -> GrownMesh {
        self.mesh
    }
}
