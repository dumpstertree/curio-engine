use crate::runtime::{AnimationState, AnimationStateData, Atlas, Skeleton, SkeletonData, SkeletonJson};
use crate::{SpineAnimation, SpineFrame, SpineMesh};
use curio_core::AssetCommon;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::Arc;
use zip::ZipArchive;

/// A Spine export (skeleton json, atlas and its png) with every animation baked into
/// frames of triangles. It never touches the gpu: each renderer makes its own texture from `texture_png`.
pub struct SpineAsset {
    skeleton_data: Arc<SkeletonData>,
    state_data: Arc<AnimationStateData>,
    texture_png: Vec<u8>,
    animations: HashMap<String, Arc<SpineAnimation>>,
}

impl SpineAsset {
    /// Skeleton units to world units: Spine exports in pixels, the engine works in metres.
    pub const SCALE: f32 = 0.01;

    /// Reads a zip holding one `.json` skeleton, one `.atlas` and one `.png`.
    pub fn from_zip(data: &[u8]) -> Result<SpineAsset, String> {
        let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|error| error.to_string())?;
        let mut json = Vec::new();
        let mut atlas = Vec::new();
        let mut png = Vec::new();
        for index in 0..archive.len() {
            let mut file = archive.by_index(index).map_err(|error| error.to_string())?;
            let name = file.name().to_string();
            let target = if name.ends_with(".json") {
                &mut json
            } else if name.ends_with(".atlas") {
                &mut atlas
            } else if name.ends_with(".png") {
                &mut png
            } else {
                continue;
            };
            file.read_to_end(target)
                .map_err(|error| error.to_string())?;
        }
        if json.is_empty() || atlas.is_empty() || png.is_empty() {
            return Err("Missing .json or .atlas or .png in ZIP".into());
        }
        Self::from_parts(&json, &atlas, png)
    }

    /// Builds the asset from an export's three files and bakes every animation.
    pub fn from_parts(json: &[u8], atlas: &[u8], texture_png: Vec<u8>) -> Result<SpineAsset, String> {
        let atlas = Arc::new(Atlas::new(atlas, "").map_err(|error| error.to_string())?);
        let mut reader = SkeletonJson::new(atlas);
        reader.set_scale(Self::SCALE);
        let skeleton_data = Arc::new(
            reader
                .read_skeleton_data(json)
                .map_err(|error| error.to_string())?,
        );
        let state_data = Arc::new(AnimationStateData::new(skeleton_data.clone()));
        let animations = Self::bake(&skeleton_data, &state_data);
        Ok(SpineAsset { skeleton_data, state_data, texture_png, animations })
    }

    pub fn skeleton_data(&self) -> Arc<SkeletonData> {
        self.skeleton_data.clone()
    }
    pub fn state_data(&self) -> Arc<AnimationStateData> {
        self.state_data.clone()
    }
    pub fn texture_png(&self) -> &[u8] {
        &self.texture_png
    }
    pub fn animation(&self, name: &str) -> Option<Arc<SpineAnimation>> {
        self.animations.get(name).cloned()
    }
    /// Every baked animation's name, sorted.
    pub fn animation_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.animations.keys().cloned().collect();
        names.sort();
        names
    }
    pub fn bone_count(&self) -> usize {
        self.skeleton_data.bones().count()
    }
    pub fn slot_count(&self) -> usize {
        self.skeleton_data.slots().count()
    }

    fn bake(skeleton_data: &Arc<SkeletonData>, state_data: &Arc<AnimationStateData>) -> HashMap<String, Arc<SpineAnimation>> {
        const QUAD_INDICES: [u32; 6] = [0, 1, 2, 2, 3, 0];
        let delta = 1.0 / SpineAnimation::FPS;
        let names: Vec<String> = skeleton_data
            .animations()
            .map(|animation| animation.name().to_string())
            .collect();

        // baked one at a time: every skeleton shares the skin's attachments, whose refcounts
        // spine-c changes without atomics, so baking on several threads frees them under each other
        names
            .into_iter()
            .filter_map(|name| {
                let animation = skeleton_data.find_animation(&name)?;
                let mut skeleton = Skeleton::new(skeleton_data.clone());
                skeleton.set_to_setup_pose();
                let mut state = AnimationState::new(state_data.clone());
                state.set_animation(0, &animation, false);

                let frame_count = f32::ceil(animation.duration() * SpineAnimation::FPS).max(1.0) as usize;
                let mut world_buf: Vec<f32> = Vec::new();
                let mut frames: Vec<Arc<SpineFrame>> = Vec::with_capacity(frame_count);
                for _ in 0..frame_count {
                    skeleton.update(delta);
                    state.update(delta);
                    state.apply(&mut skeleton);
                    skeleton.update_world_transform();

                    let mut z = 0.0f32;
                    let mut meshes: Vec<SpineMesh> = Vec::new();
                    for slot in skeleton.draw_order() {
                        z -= 0.01;
                        let Some(attachment) = slot.attachment() else {
                            continue;
                        };
                        if let Some(region) = attachment.as_region() {
                            let mut world = [0.0f32; 8];
                            unsafe {
                                region.compute_world_vertices(&slot.bone(), &mut world, 0, 2);
                            }
                            let uvs = region.uvs();
                            let positions = (0..4)
                                .map(|i| [world[i * 2], world[i * 2 + 1], z])
                                .collect();
                            let uvs = (0..4).map(|i| [uvs[i * 2], uvs[i * 2 + 1]]).collect();
                            meshes.push(SpineMesh::new(positions, uvs, QUAD_INDICES.to_vec()));
                        } else if let Some(mesh) = attachment.as_mesh() {
                            let world_len = mesh.world_vertices_length() as usize;
                            world_buf.clear();
                            world_buf.resize(world_len, 0.0);
                            unsafe {
                                mesh.compute_world_vertices(&slot, 0, world_len as i32, &mut world_buf, 0, 2);
                            }
                            let uvs: &[f32] = unsafe { std::slice::from_raw_parts(mesh.uvs() as *const f32, world_len) };
                            let triangles: &[u16] = unsafe { std::slice::from_raw_parts(mesh.triangles(), mesh.triangles_count() as usize) };
                            let positions = (0..world_len / 2)
                                .map(|i| [world_buf[i * 2], world_buf[i * 2 + 1], z])
                                .collect();
                            let uvs = (0..world_len / 2)
                                .map(|i| [uvs[i * 2], uvs[i * 2 + 1]])
                                .collect();
                            meshes.push(SpineMesh::new(positions, uvs, triangles.iter().map(|&i| i as u32).collect()));
                        }
                    }
                    frames.push(Arc::new(SpineFrame::new(meshes)));
                }
                Some((name, Arc::new(SpineAnimation::new(frames))))
            })
            .collect()
    }
}

impl AssetCommon<SpineAsset> for SpineAsset {
    fn from_bits(bits: &Vec<u8>) -> SpineAsset {
        match SpineAsset::from_zip(bits) {
            Ok(asset) => asset,
            Err(error) => panic!("Err {}", error),
        }
    }
}
