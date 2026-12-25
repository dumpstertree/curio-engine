use crate::ViewMode;
use curio_core::TextureAsset;
use curio_editor_api::{DrawnMesh, DrawnVegetation, GpuTexture, MeshData, Vertex};
use editor_meshes::vegetation;
use plants::{flat_foliage, foliage_settings, vegetation_vertex};
use plants_core::{Foliage, Grown, GrownMesh, Picture};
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
    // each level's meshes, by layer
    levels: Vec<Vec<Part>>,
}

// a layer's, whether it is cut out, the mesh, the mesh with the wind weight as its u, and how it sways and takes light
type Part = (u16, bool, Arc<MeshData>, Arc<MeshData>, Arc<DrawnVegetation>);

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
                let flat = flat_foliage(&grown);
                let of = |layer: u16| if level.flat { flat } else { grown.foliage[layer as usize] };
                let mut parts = split(&level.bark, |_| grown.bark);
                parts.extend(split(&level.leaves, of));
                parts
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
        for (layer, cutout, mesh, wind, vegetation) in meshes {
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
                vegetation: Some(vegetation.clone()),
            });
        }
        out
    }
}

fn split(mesh: &GrownMesh, foliage: impl Fn(u16) -> Foliage) -> Vec<Part> {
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
            let sways = vegetation(
                part.vertices
                    .iter()
                    .map(|v| vegetation_vertex(v, 0).vertex()),
                &[foliage_settings(&foliage(layer))],
            );
            (layer, part.cutout, Arc::new(MeshData { vertices, indices: part.indices.clone() }), Arc::new(MeshData { vertices: wind, indices: part.indices }), sways)
        })
        .collect()
}
