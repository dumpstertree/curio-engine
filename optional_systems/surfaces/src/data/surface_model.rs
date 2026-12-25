use curio_core::{ASSET_UID_SHADER_LIT, Assets, Color, Matrix4x4, TextureAsset};
use ext_rendering::data::{material::ShaderDesc, mesh::Vertex};
use ext_rendering::{DrawCall, Material, Mesh};
use std::sync::Arc;
use surfaces_core::{Made, Picture, Surface};

/// A surface ready to draw: a mesh and a material for each of its pictures.
#[derive(Clone)]
pub struct SurfaceModel {
    /// The plain data, for what is where and what had to be put right.
    pub surface: Arc<Surface>,
    pub sheets: Vec<(Arc<Mesh>, Arc<Material>)>,
}

fn material(picture: &Picture) -> Arc<Material> {
    let texture = TextureAsset::new_from_buffer(Some("surface"), picture.width, picture.height, &picture.rgba);
    let mut material = Material::new("surface", Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_LIT), false);
    material.set_texture_with_label(Some(Arc::new(texture)), "diffuse");
    material.cutout_shadows = true;
    material.finalize();
    Arc::new(material)
}

impl SurfaceModel {
    /// Makes all of `surface`.
    pub fn new(surface: Arc<Surface>) -> SurfaceModel {
        SurfaceModel::of(surface.clone(), &surface.make_all())
    }

    /// Takes what was made of `surface` already, as on another thread.
    pub fn of(surface: Arc<Surface>, made: &Made) -> SurfaceModel {
        let sheets = made
            .sheets
            .iter()
            .map(|sheet| {
                let vertices = sheet
                    .vertices
                    .iter()
                    .map(|v| Vertex::new(v.position, v.normal, [1.0; 4], v.uv, [0.0; 2]))
                    .collect();
                (Arc::new(Mesh::new("surface".to_string(), vertices, sheet.indices.clone(), Matrix4x4::default())), material(&sheet.picture))
            })
            .collect();
        SurfaceModel { surface, sheets }
    }

    /// One draw call for each picture.
    pub fn draw_calls(&self, matrix: &Matrix4x4, cast_shadows: bool) -> Vec<DrawCall> {
        self.sheets
            .iter()
            .map(|(mesh, material)| DrawCall::draw_mesh_single(mesh.clone(), material.clone(), *matrix, Color::white(), cast_shadows))
            .collect()
    }
}
