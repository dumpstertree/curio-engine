use crate::PileModelLevel;
use curio_core::{ASSET_UID_SHADER_LIT, Assets, Color, Matrix4x4, TextureAsset};
use ext_rendering::data::{material::ShaderDesc, mesh::Vertex};
use ext_rendering::{DrawCall, Material, Mesh};
use piles_core::{Built, PileMesh};
use std::sync::Arc;

/// A built pile, or a `PileGroup` of them, ready to draw: one mesh for each level, and one material.
#[derive(Clone)]
pub struct PileModel {
    pub levels: Vec<PileModelLevel>,
    pub material: Arc<Material>,
    /// The plain data it was made from, for its measurements, pieces and what did not fit.
    pub built: Built,
}

impl PileModel {
    pub fn new(built: Built) -> PileModel {
        let picture = &built.picture;
        let texture = Arc::new(if picture.width > 0 && picture.height > 0 {
            TextureAsset::new_from_buffer(Some("pile"), picture.width, picture.height, &picture.rgba)
        } else {
            TextureAsset::new_from_buffer(Some("pile"), 1, 1, &[255; 4])
        });
        let mut material = Material::new("pile", Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_LIT), false);
        material.set_texture_with_label(Some(texture), "diffuse");
        material.finalize();
        let levels = built
            .levels
            .iter()
            .enumerate()
            .map(|(i, level)| PileModelLevel {
                from: level.from,
                casts_shadows: level.casts_shadows,
                mesh: mesh(&format!("pile {i}"), &level.mesh),
            })
            .collect();
        PileModel { levels, material: Arc::new(material), built }
    }

    /// The level drawn `distance` metres from the camera.
    pub fn level_at(&self, distance: f32) -> usize {
        self.levels
            .iter()
            .rposition(|x| distance >= x.from)
            .unwrap_or(0)
    }

    /// What it looks like at `matrix` and detail level `level`: one draw call.
    pub fn draw_calls(&self, matrix: &Matrix4x4, level: usize, tint: Color, cast_shadows: bool) -> Vec<DrawCall> {
        let Some(level) = self.levels.get(level).or(self.levels.first()) else { return vec![] };
        level
            .mesh
            .iter()
            .map(|mesh| DrawCall::draw_mesh_single(mesh.clone(), self.material.clone(), *matrix, tint, cast_shadows && level.casts_shadows))
            .collect()
    }
}

// the piece and part go in the second uv, for a shader of the game's own
fn mesh(name: &str, built: &PileMesh) -> Option<Arc<Mesh>> {
    if built.is_empty() {
        return None;
    }
    let vertices = built
        .vertices
        .iter()
        .map(|v| Vertex::new(v.position, v.normal, [1.0; 4], v.uv, [v.piece as f32, v.part as f32]))
        .collect();
    Some(Arc::new(Mesh::new(name.to_string(), vertices, built.indices.clone(), Matrix4x4::default())))
}
