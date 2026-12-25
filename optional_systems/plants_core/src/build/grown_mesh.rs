use crate::PlantVertex;

/// The triangles of one material. Three `indices` make a triangle, counter-clockwise from its front. What is seen from both
/// sides (`Foliage::two_sided`) is here once, so it has to be drawn without leaving out backs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GrownMesh {
    pub vertices: Vec<PlantVertex>,
    pub indices: Vec<u32>,
    /// Drawn with see-through parts cut out, and so its shadow follows its picture.
    pub cutout: bool,
}

impl GrownMesh {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// The triangles each layer made, by layer.
    pub fn by_layer(&self) -> Vec<(u16, GrownMesh)> {
        let mut out: Vec<(u16, GrownMesh)> = vec![];
        for tri in self.indices.as_chunks::<3>().0 {
            let layer = self.vertices[tri[0] as usize].layer;
            let at = match out.iter().position(|(x, _)| *x == layer) {
                Some(i) => i,
                None => {
                    out.push((layer, GrownMesh { cutout: self.cutout, ..Default::default() }));
                    out.len() - 1
                }
            };
            let mesh = &mut out[at].1;
            for &i in tri {
                mesh.indices.push(mesh.vertices.len() as u32);
                mesh.vertices.push(self.vertices[i as usize]);
            }
        }
        out
    }
}
