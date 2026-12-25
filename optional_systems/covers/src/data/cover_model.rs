use crate::data::kept_tile::KeptTile;
use covers_core::{Colour, Cover, CoverMesh, CoverVertex, Picture};
use curio_core::{ASSET_UID_SHADER_VEGETATION, Assets, Color, Matrix4x4, TextureAsset};
use design_assets::foliage_settings;
use ext_rendering::data::{material::ShaderDesc, mesh::Vertex};
use ext_rendering::{DrawCall, Material, Mesh, VegetationSettings, VegetationVertex};
use std::collections::HashMap;
use std::sync::Arc;

// so walking back and forth over a line between two steps builds nothing again
const KEPT_FOR: u64 = 300;
// metres the stain lies over the ground
const LIFT: f32 = 0.01;
// the most squares the stain's sheet has along a side
const SHEET: usize = 160;

/// A cover ready to draw. It holds the tiles near the camera, builds those that come near and drops those left behind.
#[derive(Clone)]
pub struct CoverModel {
    /// The plain data, for what grows where and what had to be put right.
    pub cover: Arc<Cover>,
    pub material: Arc<Material>,
    sheet: Option<(Arc<Mesh>, Arc<Material>)>,
    // where each layer's settings are in the material
    slots: Vec<u8>,
    tiles: HashMap<([i32; 2], usize), KeptTile>,
    drawings: u64,
}

fn material(picture: &Picture, settings: &[VegetationSettings]) -> Arc<Material> {
    let texture = TextureAsset::new_from_buffer(Some("cover"), picture.width, picture.height, &picture.rgba);
    let mut material = Material::new("cover", Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_VEGETATION), false);
    material.set_texture_with_label(Some(Arc::new(texture)), "diffuse");
    material.cutout_shadows = true;
    material.set_vegetation(settings);
    material.finalize();
    Arc::new(material)
}

impl CoverModel {
    /// `stain`, in pixels to a metre, lays the cover's stain over the ground; 0 leaves the ground alone. It is mixed with
    /// `ground`, the ground's own colour, or with what the cover's ground says it is, or broken up into pixels where that is not known.
    pub fn new(cover: Arc<Cover>, stain: f32, ground: Option<Colour>) -> CoverModel {
        let sheet = cover.bounds().filter(|_| stain > 0.0).and_then(|(lo, hi)| {
            let stain = cover.stain(lo, hi, stain);
            let there = stain.picture.rgba.chunks(4).any(|x| x[3] > 0);
            let picture = match ground {
                _ if cover.ground_colour(lo).is_some() => {
                    let mut solid = stain.picture.clone();
                    let (w, h) = (solid.width, solid.height);
                    for (i, p) in solid.rgba.chunks_mut(4).enumerate().filter(|x| x.1[3] > 0) {
                        let uv = [(i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5];
                        let at = [lo[0] + (hi[0] - lo[0]) * uv[0] / w as f32, lo[1] + (hi[1] - lo[1]) * uv[1] / h as f32];
                        let own = Colour::new(p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
                        let mixed = cover
                            .ground_colour(at)
                            .unwrap_or(own)
                            .mix(own, p[3] as f32 / 255.0);
                        p[..3].copy_from_slice(&mixed.bytes());
                        p[3] = 255;
                    }
                    solid
                }
                Some(ground) => {
                    // solid wherever anything grows, and the ground itself where nothing does
                    let mut solid = stain.over(ground);
                    for (p, own) in solid.rgba.chunks_mut(4).zip(stain.picture.rgba.chunks(4)) {
                        p[3] = if own[3] > 0 { 255 } else { 0 };
                    }
                    solid
                }
                None => stain.cut_out(),
            };
            there.then(|| (Arc::new(sheet(&cover, lo, hi)), material(&picture, &[foliage_settings(&cover.stain_foliage())])))
        });
        let mut settings = vec![];
        let slots = cover
            .foliage
            .iter()
            .map(|x| VegetationSettings::slot(&mut settings, foliage_settings(x)))
            .collect();
        CoverModel {
            material: material(cover.picture(), &settings),
            slots,
            cover,
            sheet,
            tiles: HashMap::new(),
            drawings: 0,
        }
    }

    /// What it looks like at `matrix` from `eye`, a place in the cover's own space: a draw call for each tile near enough
    /// to see anything of, and one for the stain.
    pub fn draw_calls(&mut self, matrix: &Matrix4x4, eye: [f32; 3], tint: Color, cast_shadows: bool) -> Vec<DrawCall> {
        self.drawings += 1;
        let now = self.drawings;
        let near = self.cover.in_reach(eye);
        let missing: Vec<_> = near
            .iter()
            .filter(|x| !self.tiles.contains_key(x))
            .copied()
            .collect();
        for (key, built) in missing.iter().zip(self.cover.build(&missing)) {
            self.tiles
                .insert(*key, KeptTile { mesh: mesh("cover", &built, &self.slots), used: now });
        }
        let mut out = vec![];
        if let Some((mesh, material)) = &self.sheet {
            out.push(DrawCall::draw_mesh_single(mesh.clone(), material.clone(), *matrix, tint, false));
        }
        for key in near {
            let Some(tile) = self.tiles.get_mut(&key) else { continue };
            tile.used = now;
            if let Some(mesh) = &tile.mesh {
                let [x, y, z] = self.cover.origin(key.0);
                let at = Matrix4x4::from_raw([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, y, z, 1.0]]);
                out.push(DrawCall::draw_mesh_single(mesh.clone(), self.material.clone(), Matrix4x4::multiply(matrix, &at), tint, cast_shadows));
            }
        }
        self.tiles.retain(|_, x| x.used + KEPT_FOR > now);
        out
    }

    /// How many triangles the tiles seen from `eye` come to, without the stain's.
    pub fn triangles(&self, eye: [f32; 3]) -> usize {
        self.cover
            .in_reach(eye)
            .iter()
            .filter_map(|x| self.tiles.get(x)?.mesh.as_ref())
            .map(|x| x.indicies.len() / 3)
            .sum()
    }
}

/// A built corner as the vegetation shader takes it, with its settings at `slot` in its material.
pub fn vegetation_vertex(v: &CoverVertex, slot: u8) -> VegetationVertex {
    VegetationVertex {
        position: v.position,
        normal: v.normal,
        uv: v.uv,
        root: v.root,
        lean: v.lean,
        branch: 0.0,
        flutter: v.flutter,
        phase: v.phase,
        inner: v.inner,
        layer: slot,
    }
}

fn mesh(name: &str, built: &CoverMesh, slots: &[u8]) -> Option<Arc<Mesh>> {
    if built.is_empty() {
        return None;
    }
    let vertices = built
        .vertices
        .iter()
        .map(|v| vegetation_vertex(v, slots.get(v.layer as usize).copied().unwrap_or(0)).vertex())
        .collect();
    Some(Arc::new(Mesh::new(name.to_string(), vertices, built.indices.clone(), Matrix4x4::default())))
}

// a sheet over the ground from `lo` to `hi`, following it up and down
fn sheet(cover: &Cover, lo: [f32; 2], hi: [f32; 2]) -> Mesh {
    let count = [0, 1].map(|i| ((hi[i] - lo[i]).ceil() as usize).clamp(1, SHEET));
    let mut vertices = vec![];
    let mut indices = vec![];
    for v in 0..=count[1] {
        for u in 0..=count[0] {
            let uv = [u as f32 / count[0] as f32, v as f32 / count[1] as f32];
            let at = [0, 1].map(|i| lo[i] + (hi[i] - lo[i]) * uv[i]);
            let normal = cover.ground_normal(at);
            vertices.push(Vertex::new([at[0], cover.ground_at(at) + LIFT, at[1]], normal, [0.0; 4], uv, [0.0; 2]));
            if u < count[0] && v < count[1] {
                let (a, b) = ((v * (count[0] + 1) + u) as u32, ((v + 1) * (count[0] + 1) + u) as u32);
                indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
    }
    Mesh::new("cover stain".to_string(), vertices, indices, Matrix4x4::default())
}
