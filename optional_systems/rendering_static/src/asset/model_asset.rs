use std::{collections::HashMap, sync::Arc};

use curio_core::{ASSET_UID_SHADER_LIT, ASSET_UID_SHADER_PAINTERLY, ASSET_UID_SHADER_UNLIT, ASSET_UID_TEXTURE_DEFAULT, AssetCommon, Assets, Matrix4x4, Random, TextureAsset};
use ext_rendering::{
    Material, Mesh,
    data::{material::ShaderDesc, mesh::Vertex},
};
//data

#[derive(Clone)]
pub struct ModelAsset {
    pub instance_id: i32,
    pub mesh: Vec<Arc<Mesh>>,
    pub materials: Vec<Arc<Material>>,
    /// For each entry of `mesh`, the index into `materials` it is drawn with.
    /// Missing or out-of-range entries fall back to `materials[0]`.
    pub mesh_materials: Vec<usize>,
}

// construction
impl ModelAsset {
    pub fn new(mesh: Vec<Arc<Mesh>>, materials: Vec<Arc<Material>>) -> ModelAsset {
        ModelAsset {
            instance_id: Random::range_int(-9999999, 99999999),
            mesh,
            materials,
            mesh_materials: Vec::new(),
        }
    }
    /// Like `new`, but `mesh_materials[i]` names the material `mesh[i]` is drawn with.
    pub fn with_mesh_materials(mesh: Vec<Arc<Mesh>>, materials: Vec<Arc<Material>>, mesh_materials: Vec<usize>) -> ModelAsset {
        ModelAsset { mesh_materials, ..ModelAsset::new(mesh, materials) }
    }
}
// public
impl ModelAsset {
    /// Every mesh with the material it is drawn with. Meshes are skipped when the model has no materials.
    pub fn parts(&self) -> impl Iterator<Item = (&Arc<Mesh>, &Arc<Material>)> {
        self.mesh.iter().enumerate().filter_map(|(i, mesh)| {
            let slot = material_slot(&self.mesh_materials, self.materials.len(), i)?;
            Some((mesh, &self.materials[slot]))
        })
    }
}
/// The material index for mesh `i`: its own if it is in range, else 0, else none when there are no materials.
fn material_slot(mesh_materials: &[usize], material_count: usize, i: usize) -> Option<usize> {
    if material_count == 0 {
        return None;
    }
    match mesh_materials.get(i) {
        Some(&slot) if slot < material_count => Some(slot),
        _ => Some(0),
    }
}
// private
impl ModelAsset {
    pub fn unwrap_gltf(data: &[u8], shaders: HashMap<String, Arc<ShaderDesc>>) -> Option<(Vec<Arc<Mesh>>, Vec<Arc<Material>>, Vec<usize>)> {
        // Import GLTF directly from memory slice
        let (gltf, buffers, images) = gltf::import_slice(data).ok()?;

        let mut all_meshes = Vec::with_capacity(gltf.meshes().len());
        let mut all_materials = Vec::with_capacity(gltf.materials().len());
        let mut all_mesh_materials = Vec::with_capacity(gltf.meshes().len());

        println!("unwrapping gltf");
        // --- Materials ---
        if gltf.materials().count() == 0 {
            println!("no mat: unlit material");

            let s = shaders.get("assets/shader/unlit_shader.shader").unwrap();

            // let shader_desc = AssetLoader::load_shader_desc("assets/shader/unlit_shader.shader");
            all_materials.push(Arc::new(Material::new("gltf", s.clone(), true)));
        } else {
            println!("unwrapping materials: {}", gltf.materials().len());

            for material in gltf.materials() {
                println!("unwrapping material");

                let pbr = material.pbr_metallic_roughness();

                let texture_asset = if let Some(tex_info) = pbr.base_color_texture() {
                    let image = &images[tex_info.texture().index()];
                    let mut pixels = image.pixels.clone();

                    // Convert 3-channel to 4-channel (R8G8B8 → R8G8B8A8)
                    if image.format == gltf::image::Format::R8G8B8 {
                        println!("format R8G8B8");
                        let mut rgba = Vec::with_capacity((image.width * image.height * 4) as usize);
                        for chunk in pixels.chunks(3) {
                            rgba.extend_from_slice(chunk);
                            rgba.push(255); // default alpha
                        }
                        pixels = rgba;
                    } else if image.format == gltf::image::Format::R8G8B8A8 {
                        println!("format R8G8B8A8");
                    } else {
                        println!("unknown fomat type");
                    }

                    Arc::new(TextureAsset::new_from_buffer(None, image.width, image.height, &pixels))
                } else {
                    println!("default texture");

                    Assets::load_asset::<TextureAsset>(&ASSET_UID_TEXTURE_DEFAULT)
                    // TextureAsset::default()
                };

                let shader_desc: Arc<ShaderDesc>;
                // the painterly shader reads its colour from a "palette" texture rather than "diffuse"
                let mut texture_label = "diffuse";

                if material.name().unwrap().starts_with("painterly:") {
                    shader_desc = Assets::load_asset(&ASSET_UID_SHADER_PAINTERLY);
                    texture_label = "palette";
                } else if material.name().unwrap().starts_with("lit:") {
                    println!("lit material");
                    // shader_desc = shaders
                    //     .get("assets/shader/my_shader.shader")
                    //     .unwrap()
                    //     .clone();

                    shader_desc = Assets::load_asset(&ASSET_UID_SHADER_LIT);

                    // shader_desc = AssetLoader::load_shader_desc("assets/shader/my_shader.shader");
                } else if material.name().unwrap().starts_with("unlit:") {
                    println!("unlit material");
                    // shader_desc = shaders
                    //     .get("assets/shader/unlit_shader.shader")
                    //     .unwrap()
                    //     .clone();

                    shader_desc = Assets::load_asset(&ASSET_UID_SHADER_UNLIT);

                    // shader_desc = AssetLoader::load_shader_desc("assets/shader/unlit_shader.shader");
                } else {
                    println!("lit material 2");
                    // shader_desc = shaders
                    //     .get("assets/shader/my_shader.shader")
                    //     .unwrap()
                    //     .clone();

                    shader_desc = Assets::load_asset(&ASSET_UID_SHADER_LIT);

                    // shader_desc = AssetLoader::load_shader_desc("assets/shader/my_shader.shader");
                }

                let mut mat = Material::new("gltf", shader_desc.clone(), false);
                mat.set_texture_with_label(Some(texture_asset), texture_label);
                mat.finalize();
                all_materials.push(Arc::new(mat));
            }
        }

        // --- Meshes ---
        for mesh in gltf.meshes() {
            let mesh_name = mesh.name().unwrap_or("Unnamed");

            for (primitive_index, primitive) in mesh.primitives().enumerate() {
                let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));

                // Positions are required
                let positions: Vec<[f32; 3]> = reader.read_positions()?.collect();
                let vertex_count = positions.len();
                let mut vertices = vec![Vertex::default(); vertex_count];

                // Fill position data
                for (v, pos) in vertices.iter_mut().zip(positions) {
                    v.position = pos;
                }

                // Fill optional attributes
                if let Some(normals) = reader.read_normals() {
                    for (v, normal) in vertices.iter_mut().zip(normals) {
                        v.normal = normal;
                    }
                }

                if let Some(tex0) = reader.read_tex_coords(0) {
                    for (v, uv) in vertices.iter_mut().zip(tex0.into_f32()) {
                        v.uv0 = uv;
                    }
                }

                if let Some(tex1) = reader.read_tex_coords(1) {
                    for (v, uv) in vertices.iter_mut().zip(tex1.into_f32()) {
                        v.uv1 = uv;
                    }
                }

                if let Some(colors) = reader.read_colors(0) {
                    for (v, color) in vertices.iter_mut().zip(colors.into_rgba_f32()) {
                        v.color = color;
                    }
                }

                // Indices
                let indices: Vec<u32> = reader
                    .read_indices()
                    .map(|i| i.into_u32().collect())
                    .unwrap_or_default();

                let mesh_id = format!("{}:{}", mesh_name, primitive_index);
                all_meshes.push(Arc::new(Mesh::new(mesh_id, vertices, indices, Matrix4x4::default())));
                // a primitive without a material (the glTF default material) uses the first one
                all_mesh_materials.push(primitive.material().index().unwrap_or(0));
            }
        }

        Some((all_meshes, all_materials, all_mesh_materials))
    }
}
// asset
impl AssetCommon<ModelAsset> for ModelAsset {
    fn from_bits(bits: &Vec<u8>) -> ModelAsset {
        let mut all_shaders = HashMap::new();
        all_shaders.insert("assets/shader/my_shader.shader".to_string(), Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_LIT));
        all_shaders.insert("assets/shader/unlit_shader.shader".to_string(), Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_UNLIT));

        let x = ModelAsset::unwrap_gltf(bits, all_shaders).unwrap();

        return ModelAsset::with_mesh_materials(x.0, x.1, x.2);
    }
}

#[cfg(test)]
mod tests {
    use super::material_slot;

    #[test]
    fn each_mesh_uses_its_own_material() {
        let slots = [0, 1, 2];
        let got: Vec<_> = (0..3).map(|i| material_slot(&slots, 3, i)).collect();
        assert_eq!(got, vec![Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn missing_or_out_of_range_slots_fall_back_to_the_first_material() {
        assert_eq!(material_slot(&[], 2, 0), Some(0));
        assert_eq!(material_slot(&[1], 2, 1), Some(0));
        assert_eq!(material_slot(&[5], 2, 0), Some(0));
    }

    #[test]
    fn no_materials_means_nothing_to_draw() {
        assert_eq!(material_slot(&[0], 0, 0), None);
    }
}
