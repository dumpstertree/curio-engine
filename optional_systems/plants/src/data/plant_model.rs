use crate::PlantModelLevel;
use curio_core::{ASSET_UID_SHADER_VEGETATION, Assets, Color, Matrix4x4, TextureAsset};
use design_assets::foliage_settings;
use ext_rendering::data::material::ShaderDesc;
use ext_rendering::{DrawCall, Material, Mesh, VegetationSettings, VegetationVertex};
use plants_core::{Foliage, Grown, GrownMesh, PlantVertex};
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
        // layers alike share a place among the material's settings
        let mut leaf_settings = vec![];
        let slots: Vec<u8> = grown
            .foliage
            .iter()
            .map(|x| VegetationSettings::slot(&mut leaf_settings, foliage_settings(x)))
            .collect();
        // a flat picture is of all the layers together and has no one's own
        let flat = grown
            .levels
            .iter()
            .any(|x| x.flat)
            .then(|| VegetationSettings::slot(&mut leaf_settings, foliage_settings(&flat_foliage(&grown))));
        let material = |cutout: bool, settings: &[VegetationSettings]| {
            let mut material = Material::new("plant", Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_VEGETATION), false);
            material.set_texture_with_label(Some(texture.clone()), "diffuse");
            material.cutout_shadows = cutout;
            material.set_vegetation(settings);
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
                bark: mesh(&format!("plant bark {i}"), &level.bark, |_| 0),
                leaves: mesh(&format!("plant leaves {i}"), &level.leaves, |layer| match flat {
                    Some(slot) if level.flat => slot,
                    _ => slots.get(layer as usize).copied().unwrap_or(0),
                }),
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
            bark: material(false, &[foliage_settings(&grown.bark)]),
            leaves: material(true, &leaf_settings),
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

    /// The levels drawn `distance` metres from the camera, each with how far it is faded in as `DrawCall::fade` has it. The
    /// one that casts shadows is last: two only while one fades into the next.
    pub fn levels_at(&self, distance: f32) -> Vec<(usize, f32)> {
        let level = self.level_at(distance);
        let Some(from) = self.levels.get(level).map(|x| x.from) else { return vec![] };
        // over before the next begins
        let room = self
            .levels
            .get(level + 1)
            .map_or(f32::MAX, |x| x.from - from);
        let over = self.grown.level_fade.min(room);
        if level == 0 || distance - from >= over {
            return vec![(level, 1.0)];
        }
        let share = ((distance - from) / over).clamp(0.05, 1.0);
        vec![(level - 1, 1.0 - share), (level, -share)]
    }

    /// What it looks like at `matrix` from `distance` metres, fading from one detail level to the next.
    pub fn draw_calls_from(&self, matrix: &Matrix4x4, distance: f32, tint: Color, cast_shadows: bool) -> Vec<DrawCall> {
        let levels = self.levels_at(distance);
        let last = levels.len().saturating_sub(1);
        let mut out = vec![];
        for (i, (level, fade)) in levels.into_iter().enumerate() {
            let calls = self.draw_calls(matrix, level, tint, cast_shadows && i == last);
            // the models hung on it are no level's own
            let own = if i == last { calls.len() } else { calls.len() - self.model_parts() };
            out.extend(calls.into_iter().take(own).map(|x| x.faded(fade)));
        }
        out
    }

    fn model_parts(&self) -> usize {
        self.models.iter().map(|x| x.0.parts().count()).sum()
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

/// How a level that is a flat picture takes light and wind: as the leaves it has the most of, seen from both sides
pub fn flat_foliage(grown: &Grown) -> Foliage {
    let full = grown.levels.first().map(|x| &x.stats.layer_triangles);
    let most = full.and_then(|x| {
        let leaves = |i: usize| {
            grown.levels[0]
                .leaves
                .vertices
                .iter()
                .any(|v| v.layer as usize == i)
        };
        (0..x.len()).filter(|i| leaves(*i)).max_by_key(|i| x[*i])
    });
    Foliage {
        two_sided: true,
        ..most
            .and_then(|i| grown.foliage.get(i))
            .copied()
            .unwrap_or(grown.bark)
    }
}

/// A grown corner as the vegetation shader takes it, with its settings at `slot` in its material.
pub fn vegetation_vertex(v: &PlantVertex, slot: u8) -> VegetationVertex {
    let [lean, branch, flutter, phase] = v.wind;
    VegetationVertex {
        position: v.position,
        normal: v.normal,
        uv: v.uv,
        root: [0.0; 3],
        lean,
        branch,
        flutter,
        phase,
        inner: v.inner,
        layer: slot,
    }
}

// `slot` gives a layer's place among its material's settings
fn mesh(name: &str, grown: &GrownMesh, slot: impl Fn(u16) -> u8) -> Option<Arc<Mesh>> {
    if grown.is_empty() {
        return None;
    }
    let vertices = grown
        .vertices
        .iter()
        .map(|v| vegetation_vertex(v, slot(v.layer)).vertex())
        .collect();
    Some(Arc::new(Mesh::new(name.to_string(), vertices, grown.indices.clone(), Matrix4x4::default())))
}
