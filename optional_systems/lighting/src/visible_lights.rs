use crate::{DrawCallLight, LightType};
use curio_core::{FrustrumPlanes, Vector3};

/// The lights a camera can see, at most `slots` of them, and how many point lights were culled because their radius misses the frustrum.
/// A point light only reaches `radius`, so one whose sphere lies outside the frustrum cannot light a visible pixel.
/// Over `slots`, directional lights come first and point lights nearest the camera next, so the dropped ones are the farthest.
pub fn visible_lights(lights: &[DrawCallLight], frustrum: Option<&FrustrumPlanes>, camera_position: Vector3, slots: usize) -> (Vec<DrawCallLight>, usize) {
    let (visible, culled) = visible_light_indices(lights, frustrum, camera_position, slots);
    (visible.into_iter().map(|i| lights[i].clone()).collect(), culled)
}

/// `visible_lights` as indices into `lights`, in the order `visible_lights` returns them.
pub fn visible_light_indices(lights: &[DrawCallLight], frustrum: Option<&FrustrumPlanes>, camera_position: Vector3, slots: usize) -> (Vec<usize>, usize) {
    let mut visible: Vec<usize> = (0..lights.len())
        .filter(|&i| {
            let l = &lights[i];
            match (l.light_type, frustrum) {
                (LightType::Point, Some(f)) => f.intersects_sphere(Vector3::new(l.position[0], l.position[1], l.position[2]), l.radius),
                _ => true,
            }
        })
        .collect();
    let culled = lights.len() - visible.len();

    if visible.len() > slots {
        let rank = |l: &DrawCallLight| match l.light_type {
            LightType::Directional => -1.0,
            LightType::Point => (Vector3::new(l.position[0], l.position[1], l.position[2]) - camera_position).magnitude(),
        };
        visible.sort_by(|&a, &b| rank(&lights[a]).total_cmp(&rank(&lights[b])));
        visible.truncate(slots);
    }
    (visible, culled)
}
