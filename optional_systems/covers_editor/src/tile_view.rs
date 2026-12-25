use covers::vegetation_vertex;
use covers_core::{Cost, CoverMesh};
use curio_editor_api::{DrawnVegetation, MeshData, Vertex};
use editor_meshes::vegetation;
use ext_rendering::VegetationSettings;
use std::sync::Arc;

/// A tile as the editor's view draws it, each layer a mesh of its own so a click tells which it was.
pub struct TileView {
    /// The layer's place in the file, its mesh, and how that sways and takes light.
    pub layers: Vec<(usize, Arc<MeshData>, Arc<DrawnVegetation>)>,
    /// What each layer of the file costs.
    pub costs: Vec<Cost>,
}

impl TileView {
    /// `settings` has each layer's.
    pub fn new(mesh: CoverMesh, settings: &[VegetationSettings]) -> TileView {
        let mut layers: Vec<(usize, MeshData, Vec<_>)> = vec![];
        // the layers follow each other, and so do their corners
        let mut from = 0;
        for t in mesh.indices.as_chunks::<3>().0 {
            let layer = mesh.vertices[t[0] as usize].layer as usize;
            if layers.last().is_none_or(|x| x.0 != layer) {
                from = *t.iter().min().unwrap();
                layers.push((layer, MeshData::default(), vec![]));
            }
            let (_, own, weights) = layers.last_mut().unwrap();
            for i in t {
                let i = i - from;
                while own.vertices.len() <= i as usize {
                    let v = &mesh.vertices[from as usize + own.vertices.len()];
                    own.vertices
                        .push(Vertex { position: v.position, normal: v.normal, uv: v.uv });
                    weights.push(vegetation_vertex(v, 0).vertex());
                }
                own.indices.push(i);
            }
        }
        TileView {
            layers: layers
                .into_iter()
                .map(|(i, x, weights)| (i, Arc::new(x), vegetation(weights, &settings[i..=i])))
                .collect(),
            costs: mesh.layers,
        }
    }
}
