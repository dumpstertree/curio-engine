use eframe::egui;
use glam::{Mat4, Vec3};

// the projection `camera::CameraSnapshot::new` gives the preview's camera record, so overlays line up with the frame
const FOV_Y_DEG: f32 = 60.0;
const Z_NEAR: f32 = 0.1;
const Z_FAR: f32 = 512.0;

/// The editor's orbit camera. The preview engine's camera form is moved to `eye`, looking at `target`.
#[derive(Clone, Copy, Debug)]
pub struct OrbitCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
}

impl OrbitCamera {
    // the engine's forward is +Z, so a game camera looks along +Z; Spine meshes face that way and are culled from +Z
    const FRONT_YAW: f32 = std::f32::consts::PI;

    /// A three-quarter view from the -Z side that fits a sphere at `center`.
    pub fn framing(center: Vec3, radius: f32) -> OrbitCamera {
        OrbitCamera {
            yaw: Self::FRONT_YAW - 0.6,
            pitch: 0.35,
            distance: Self::fit_distance(radius),
            target: center,
        }
    }
    /// Straight along +Z at the sphere, as a game camera with no rotation sees it.
    pub fn framing_front(center: Vec3, radius: f32) -> OrbitCamera {
        OrbitCamera {
            yaw: Self::FRONT_YAW,
            pitch: 0.0,
            distance: Self::fit_distance(radius),
            target: center,
        }
    }
    /// At `eye`, looking at `target`.
    pub fn looking(eye: Vec3, target: Vec3) -> OrbitCamera {
        let back = eye - target;
        let distance = back.length().max(0.05);
        OrbitCamera {
            yaw: back.x.atan2(back.z),
            pitch: (back.y / distance).clamp(-1.0, 1.0).asin().clamp(-1.5, 1.5),
            distance,
            target,
        }
    }
    fn fit_distance(radius: f32) -> f32 {
        let half_fov = (FOV_Y_DEG * 0.5).to_radians();
        (radius.max(0.25) / half_fov.sin() * 1.1).min(Z_FAR * 0.5)
    }
    pub fn eye(&self) -> Vec3 {
        let x = self.distance * self.pitch.cos() * self.yaw.sin();
        let y = self.distance * self.pitch.sin();
        let z = self.distance * self.pitch.cos() * self.yaw.cos();
        self.target + Vec3::new(x, y, z)
    }
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let proj = Mat4::perspective_rh(FOV_Y_DEG.to_radians(), aspect.max(0.0001), Z_NEAR, Z_FAR);
        proj * Mat4::look_at_rh(self.eye(), self.target, Vec3::Y)
    }
    pub fn apply_input(&mut self, drag_delta: egui::Vec2, scroll_delta: f32) {
        self.yaw -= drag_delta.x * 0.01;
        self.pitch = (self.pitch + drag_delta.y * 0.01).clamp(-1.5, 1.5);
        self.distance = (self.distance * (1.0 - scroll_delta * 0.001)).clamp(0.05, Z_FAR * 0.9);
    }
}
