use curio_core::{ASSET_UID_SHADER_LIT, AssetCommon, Assets, ExtensionsF32, Matrix4x4, TextureAsset};
use ext_rendering::{
    Material, Mesh,
    data::{material::ShaderDesc, mesh::Vertex},
};
use rendering_static::ModelAsset;
use spine::{SpineAnimation, SpineAsset};
use std::collections::HashMap;
use std::sync::Arc;

/// A `SpineAsset` with every baked frame turned into meshes the 3D renderer draws.
pub struct ModelAssetAnimated {
    material: Arc<Material>,
    spine: Arc<SpineAsset>,
    cached_animation_frames: HashMap<String, Arc<AnimationAsset>>,
}

impl ModelAssetAnimated {
    pub fn material(&self) -> Arc<Material> {
        self.material.clone()
    }
    pub fn set_material(&mut self, material: Arc<Material>) {
        self.material = material;
    }
    pub fn instantiate(&self) -> ModelAssetAnimated {
        ModelAssetAnimated {
            material: self.material.clone(),
            spine: self.spine.clone(),
            cached_animation_frames: self.cached_animation_frames.clone(),
        }
    }

    pub fn new(material: Arc<Material>, spine: Arc<SpineAsset>) -> ModelAssetAnimated {
        let mut cached_animation_frames = HashMap::new();
        for name in spine.animation_names() {
            if let Some(animation) = spine.animation(&name) {
                cached_animation_frames.insert(name, Arc::new(Self::meshes_for(&animation, &material)));
            }
        }
        ModelAssetAnimated { material, spine, cached_animation_frames }
    }

    /// The baked spine data this asset draws, shared with any other renderer of it.
    pub fn spine(&self) -> Arc<SpineAsset> {
        self.spine.clone()
    }
    /// Every baked animation's name, sorted.
    pub fn animation_names(&self) -> Vec<String> {
        self.spine.animation_names()
    }
    pub fn bone_count(&self) -> usize {
        self.spine.bone_count()
    }
    pub fn slot_count(&self) -> usize {
        self.spine.slot_count()
    }

    pub fn get_animation(&self, name: &str) -> Arc<AnimationAsset> {
        self.cached_animation_frames
            .get(name)
            .cloned()
            .unwrap_or_else(|| panic!("unknown animation: {}", name))
    }

    fn meshes_for(animation: &SpineAnimation, material: &Arc<Material>) -> AnimationAsset {
        let frames = animation
            .frames()
            .iter()
            .map(|frame| {
                let models = frame
                    .meshes()
                    .iter()
                    .map(|spine_mesh| {
                        let vertices = spine_mesh
                            .positions
                            .iter()
                            .zip(spine_mesh.uvs.iter())
                            .map(|(position, uv)| Vertex {
                                position: *position,
                                uv0: *uv,
                                uv1: *uv,
                                normal: [0.0, 0.0, 1.0],
                                color: [1.0, 1.0, 1.0, 1.0],
                            })
                            .collect();
                        let mesh = Arc::new(Mesh::new("spine".into(), vertices, spine_mesh.indices.clone(), Matrix4x4::default()));
                        Arc::new(ModelAsset::new(vec![mesh], vec![material.clone()]))
                    })
                    .collect();
                Arc::new(FrameAsset::new(models))
            })
            .collect();
        AnimationAsset::new(frames)
    }
}
impl AssetCommon<ModelAssetAnimated> for ModelAssetAnimated {
    fn from_bits(bits: &Vec<u8>) -> ModelAssetAnimated {
        let spine = match SpineAsset::from_zip(bits) {
            Ok(spine) => spine,
            Err(error) => panic!("Err {}", error),
        };
        let image = image::load_from_memory_with_format(spine.texture_png(), image::ImageFormat::Png).unwrap();
        let texture = TextureAsset::new_from_image(None, &image);
        let shader_desc = Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_LIT);
        let mut material = Material::new("Mat", shader_desc.clone(), false);
        material.set_texture_with_label(Some(Arc::new(texture)), "diffuse");
        material.finalize();
        ModelAssetAnimated::new(Arc::new(material), Arc::new(spine))
    }
}

pub struct AnimationAsset {
    frames: Vec<Arc<FrameAsset>>,
}

impl AnimationAsset {
    pub fn new(frames: Vec<Arc<FrameAsset>>) -> AnimationAsset {
        AnimationAsset { frames }
    }

    pub fn all_frames(&self) -> &[Arc<FrameAsset>] {
        &self.frames
    }

    pub fn get_frame_num_for_normalized_time(&self, time_01: f32, looping: bool) -> usize {
        if self.frames.is_empty() {
            return 0;
        }

        let t = if looping { time_01.repeat(1.0) } else { time_01.clamp(0.0, 1.0) };

        f32::round((self.frames.len() - 1) as f32 * t) as usize
    }

    pub fn frame_for_index(&self, index: usize) -> Arc<FrameAsset> {
        self.frames
            .get(index)
            .cloned()
            .unwrap_or_else(|| Arc::new(FrameAsset { mesh: Vec::new() }))
    }

    pub fn frame_for_time() {
        todo!()
    }
}

pub struct FrameAsset {
    mesh: Vec<Arc<ModelAsset>>,
}

impl FrameAsset {
    pub fn new(mesh: Vec<Arc<ModelAsset>>) -> FrameAsset {
        FrameAsset { mesh }
    }

    pub fn mesh(&self) -> &[Arc<ModelAsset>] {
        &self.mesh
    }
}
