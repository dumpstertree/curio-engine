use covers_core::{Cost, CoverMesh};
use curio_editor_api::{MeshData, Vertex};
use std::sync::Arc;

/// A tile as the editor's view draws it, each layer a mesh of its own so a click tells which it was.
pub struct TileView {
    /// The layer's place in the file, and its mesh.
    pub layers: Vec<(usize, Arc<MeshData>)>,
    /// What each layer of the file costs.
    pub costs: Vec<Cost>,
}

impl TileView {
    pub fn new(mesh: CoverMesh) -> TileView {
        let mut layers: Vec<(usize, MeshData)> = vec![];
        // the layers follow each other, and so do their corners
        let mut from = 0;
        for t in mesh.indices.as_chunks::<3>().0 {
            let layer = mesh.vertices[t[0] as usize].sway[3] as usize;
            if layers.last().is_none_or(|x| x.0 != layer) {
                from = *t.iter().min().unwrap();
                layers.push((layer, MeshData::default()));
            }
            let own = &mut layers.last_mut().unwrap().1;
            for i in t {
                let i = i - from;
                while own.vertices.len() <= i as usize {
                    let v = &mesh.vertices[from as usize + own.vertices.len()];
                    own.vertices
                        .push(Vertex { position: v.position, normal: v.normal, uv: v.uv });
                }
                own.indices.push(i);
            }
        }
        TileView {
            layers: layers.into_iter().map(|(i, x)| (i, Arc::new(x))).collect(),
            costs: mesh.layers,
        }
    }
}
