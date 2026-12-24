use crate::ViewMode;
use curio_core::TextureAsset;
use curio_editor_api::{DrawnMesh, GpuTexture, MeshData, Vertex};
use plants_core::{Grown, GrownMesh, Picture};
use std::sync::Arc;

// colours for "Colour by layer", in turn
const LAYER_COLOURS: [[f32; 3]; 8] = [[0.85, 0.45, 0.3], [0.35, 0.65, 0.9], [0.95, 0.8, 0.3], [0.5, 0.85, 0.45], [0.8, 0.45, 0.85], [0.3, 0.85, 0.8], [0.95, 0.55, 0.65], [0.65, 0.6, 0.45]];

/// A grown plant as the editor's view draws it: each level's meshes by layer, and its picture on the GPU.
pub struct GrownView {
    pub grown: Grown,
    picture: GpuTexture,
    // the picture's shape alone, white, for the plain views
    mask: GpuTexture,
    ramp: GpuTexture,
    // each level's meshes: layer, cut out, the mesh, and the mesh with the wind weight as its u
    levels: Vec<Vec<(u16, bool, Arc<MeshData>, Arc<MeshData>)>>,
}

impl GrownView {
    pub fn new(grown: Grown) -> GrownView {
        let texture = |p: &Picture| {
            let asset = Arc::new(if p.width > 0 && p.height > 0 {
                TextureAsset::new_from_buffer(Some("plant"), p.width, p.height, &p.rgba)
            } else {
                TextureAsset::new_from_buffer(Some("plant"), 1, 1, &[255; 4])
            });
            // the view is a field of the texture asset, which the Arc keeps where it is
            unsafe { GpuTexture::new((&asset.view as *const _) as *const (), asset.clone()) }
        };
        let mut mask = grown.picture.clone();
        for p in mask.rgba.chunks_mut(4) {
            p[0] = 235;
            p[1] = 235;
            p[2] = 235;
        }
        let mut ramp = Picture::new(64, 1);
        for x in 0..64 {
            let t = x as f32 / 63.0;
            ramp.set(x, 0, [(255.0 * t) as u8, (255.0 * (1.0 - (2.0 * t - 1.0).abs())) as u8, (255.0 * (1.0 - t)) as u8, 255]);
        }
        let levels = grown
            .levels
            .iter()
            .map(|level| {
                [&level.bark, &level.leaves]
                    .into_iter()
                    .flat_map(|mesh| split(mesh))
                    .collect()
            })
            .collect();
        GrownView {
            picture: texture(&grown.picture),
            mask: texture(&mask),
            ramp: texture(&ramp),
            levels,
            grown,
        }
    }

    pub fn levels(&self) -> usize {
        self.levels.len()
    }

    /// The meshes of `level` as `mode` shows them. Each is the object of its layer, so a click picks that layer.
    pub fn drawing(&self, level: usize, mode: ViewMode, chosen: Option<u16>, alone: Option<&[u16]>) -> Vec<DrawnMesh> {
        let Some(meshes) = self.levels.get(level).or(self.levels.first()) else { return vec![] };
        let mut out = vec![];
        for (layer, cutout, mesh, wind) in meshes {
            if alone.is_some_and(|x| !x.contains(layer)) {
                continue;
            }
            let bright = if chosen == Some(*layer) { 1.45 } else { 1.0 };
            let (mesh, texture, colour, lit) = match mode {
                ViewMode::Lit | ViewMode::Wireframe => (mesh, &self.picture, [1.0; 3], true),
                ViewMode::Plain => (mesh, &self.mask, [0.85; 3], true),
                ViewMode::LeafShading => (mesh, &self.mask, if *cutout { [0.55, 0.85, 0.5] } else { [0.25; 3] }, true),
                ViewMode::Wind => (wind, &self.ramp, [1.0; 3], false),
                ViewMode::Layers => (mesh, &self.mask, LAYER_COLOURS[*layer as usize % LAYER_COLOURS.len()], true),
            };
            out.push(DrawnMesh {
                object: *layer as usize,
                mesh: mesh.clone(),
                matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                tint: [colour[0] * bright, colour[1] * bright, colour[2] * bright, 1.0],
                texture: Some(texture.clone()),
                lit,
            });
        }
        out
    }
}

fn split(mesh: &GrownMesh) -> Vec<(u16, bool, Arc<MeshData>, Arc<MeshData>)> {
    mesh.by_layer()
        .into_iter()
        .map(|(layer, part)| {
            let vertices: Vec<Vertex> = part
                .vertices
                .iter()
                .map(|v| Vertex { position: v.position, normal: v.normal, uv: v.uv })
                .collect();
            let wind = part
                .vertices
                .iter()
                .map(|v| Vertex {
                    position: v.position,
                    normal: v.normal,
                    uv: [v.wind[0].max(v.wind[1]).max(v.wind[2]).clamp(0.0, 1.0), 0.5],
                })
                .collect();
            (layer, part.cutout, Arc::new(MeshData { vertices, indices: part.indices.clone() }), Arc::new(MeshData { vertices: wind, indices: part.indices }))
        })
        .collect()
}
