use crate::PlantModelLevel;
use curio_core::{ASSET_UID_SHADER_LIT, Assets, Color, Matrix4x4, TextureAsset};
use ext_rendering::data::{material::ShaderDesc, mesh::Vertex};
use ext_rendering::{DrawCall, Material, Mesh};
use plants_core::{Grown, GrownMesh};
use rendering_static::ModelAsset;
use std::sync::Arc;

/// A grown plant ready to draw: its levels' meshes, the two materials they share, and the models hung on it.
#[derive(Clone)]
pub struct PlantModel {
    pub levels: Vec<PlantModelLevel>,
    pub bark: Arc<Material>,
    /// Cut out by the picture, and so are its shadows.
    pub leaves: Arc<Material>,
    /// Each `mesh` layer's model, where it hangs in the plant's space.
    pub models: Vec<(Arc<ModelAsset>, Matrix4x4)>,
    /// The plain data it was made from, for its measurements, marked points and fixes.
    pub grown: Grown,
}

impl PlantModel {
    pub fn new(grown: Grown) -> PlantModel {
        let picture = &grown.picture;
        let texture = Arc::new(if picture.width > 0 && picture.height > 0 {
            TextureAsset::new_from_buffer(Some("plant"), picture.width, picture.height, &picture.rgba)
        } else {
            TextureAsset::new_from_buffer(Some("plant"), 1, 1, &[255; 4])
        });
        let material = |cutout: bool| {
            let mut material = Material::new("plant", Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_LIT), false);
            material.set_texture_with_label(Some(texture.clone()), "diffuse");
            material.cutout_shadows = cutout;
            material.finalize();
            Arc::new(material)
        };
        let levels = grown
            .levels
            .iter()
            .enumerate()
            .map(|(i, level)| PlantModelLevel {
                from: level.from,
                casts_shadows: level.casts_shadows,
                bark: mesh(&format!("plant bark {i}"), &level.bark),
                leaves: mesh(&format!("plant leaves {i}"), &level.leaves),
            })
            .collect();
        let models = grown
            .models
            .iter()
            .filter_map(|m| {
                let uid = curio_core::Assets::try_lookup_key_for_name(&m.model)?;
                let [x, y, z] = m.axes;
                let p = m.position;
                let matrix = Matrix4x4::from_raw([[x[0], x[1], x[2], 0.0], [y[0], y[1], y[2], 0.0], [z[0], z[1], z[2], 0.0], [p[0], p[1], p[2], 1.0]]);
                Some((Assets::load_asset::<ModelAsset>(&uid), matrix))
            })
            .collect();
        PlantModel {
            levels,
            bark: material(false),
            leaves: material(true),
            models,
            grown,
        }
    }

    /// The level drawn `distance` metres from the camera.
    pub fn level_at(&self, distance: f32) -> usize {
        self.levels
            .iter()
            .rposition(|x| distance >= x.from)
            .unwrap_or(0)
    }

    /// What it looks like at `matrix` and detail level `level`: a draw call per material, and its models'.
    pub fn draw_calls(&self, matrix: &Matrix4x4, level: usize, tint: Color, cast_shadows: bool) -> Vec<DrawCall> {
        let Some(level) = self.levels.get(level).or(self.levels.first()) else { return vec![] };
        let shadows = cast_shadows && level.casts_shadows;
        let mut out = vec![];
        if let Some(mesh) = &level.bark {
            out.push(DrawCall::draw_mesh_single(mesh.clone(), self.bark.clone(), *matrix, tint, shadows));
        }
        if let Some(mesh) = &level.leaves {
            out.push(DrawCall::draw_mesh_single(mesh.clone(), self.leaves.clone(), *matrix, tint, shadows));
        }
        for (model, at) in &self.models {
            let world = Matrix4x4::multiply(matrix, at);
            out.extend(
                model
                    .parts()
                    .map(|(mesh, material)| DrawCall::draw_mesh_single(mesh.clone(), material.clone(), world, tint, shadows)),
            );
        }
        out
    }
}

// wind weights go in the vertex colour, which the lit shader does not read yet, and the layer in the second uv
fn mesh(name: &str, grown: &GrownMesh) -> Option<Arc<Mesh>> {
    if grown.is_empty() {
        return None;
    }
    let vertices = grown
        .vertices
        .iter()
        .map(|v| Vertex::new(v.position, v.normal, v.wind, v.uv, [v.layer as f32, 0.0]))
        .collect();
    Some(Arc::new(Mesh::new(name.to_string(), vertices, grown.indices.clone(), Matrix4x4::default())))
}
