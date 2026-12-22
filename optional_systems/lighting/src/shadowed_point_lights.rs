use crate::{DrawCallLight, LightType, MAX_LIGHTS, PointShadowSettings, visible_light_indices};
use curio_core::{FrustrumPlanes, Vector3};

/// Of the lights the 3D pass will draw (`visible_lights`), the `max_lights` shadow-casting point lights nearest the camera, nearest first.
/// Sets their `shadow_strength`, fading as the nearest light over budget comes within `fade_distance` so a swap never pops,
/// and resets every `shadow_layer` to -1 for the renderer to fill in.
pub fn shadowed_point_lights(lights: &mut [DrawCallLight], frustrum: Option<&FrustrumPlanes>, camera_position: Vector3, settings: &PointShadowSettings) -> Vec<usize> {
    for light in lights.iter_mut() {
        light.shadow_layer = -1;
        light.shadow_strength = 0.0;
    }
    let settings = settings.clamped();
    let distance = |l: &DrawCallLight| (Vector3::new(l.position[0], l.position[1], l.position[2]) - camera_position).magnitude();
    // the sun owns the first slot
    let (visible, _) = visible_light_indices(lights, frustrum, camera_position, MAX_LIGHTS - 1);
    let mut candidates: Vec<(usize, f32)> = visible
        .into_iter()
        .filter(|&i| lights[i].light_type == LightType::Point && lights[i].cast_shadows && lights[i].radius > 0.0)
        .map(|i| (i, distance(&lights[i])))
        .collect();
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1));

    let cut = candidates.get(settings.max_lights).map(|&(_, d)| d);
    candidates.truncate(settings.max_lights);
    for &(i, d) in &candidates {
        lights[i].shadow_strength = match cut {
            Some(cut) if settings.fade_distance > 0.0 => ((cut - d) / settings.fade_distance).clamp(0.0, 1.0),
            _ => 1.0,
        };
    }
    candidates.into_iter().map(|(i, _)| i).collect()
}
