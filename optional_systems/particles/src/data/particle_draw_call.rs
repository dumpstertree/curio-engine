use crate::{ParticleBillboard, ParticleBlend, ParticleQuad, ParticleSheet};
use curio_core::{Color, Quaternion, Vector3};

/// One effect's particles for the renderer this frame, already in world space with their colour and size for this moment of their life.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleDrawCall {
    pub texture: Option<i16>,
    pub blend: ParticleBlend,
    pub billboard: ParticleBillboard,
    pub stretch: f32,
    pub sheet: Option<ParticleSheet>,
    pub positions: Vec<Vector3>,
    pub velocities: Vec<Vector3>,
    pub sizes: Vec<f32>,
    /// Radians.
    pub rotations: Vec<f32>,
    pub colors: Vec<Color>,
    pub frames: Vec<u32>,
}
impl ParticleDrawCall {
    pub fn len(&self) -> usize {
        self.positions.len()
    }
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }
    /// Quads for a camera at `camera_position` with `camera_rotation`; alpha-blended particles come back far to near.
    pub fn quads(&self, camera_position: Vector3, camera_rotation: Quaternion) -> Vec<ParticleQuad> {
        let forward = unit(camera_rotation * Vector3::forward(), Vector3::forward());
        let right = unit(Vector3::cross(forward, camera_rotation * Vector3::up()), Vector3::right());
        let up = Vector3::cross(right, forward);
        let mut order: Vec<usize> = (0..self.len()).collect();
        if self.blend == ParticleBlend::Alpha {
            let distance = |i: usize| (self.positions[i] - camera_position).magnitude();
            order.sort_by(|&a, &b| distance(b).total_cmp(&distance(a)));
        }
        order
            .into_iter()
            .map(|i| self.quad(i, camera_position, right, up))
            .collect()
    }
    fn quad(&self, i: usize, camera_position: Vector3, right: Vector3, up: Vector3) -> ParticleQuad {
        let half = self.sizes[i] * 0.5;
        let spin = |x: Vector3, y: Vector3| {
            let (sin, cos) = self.rotations[i].sin_cos();
            (x * cos + y * sin, y * cos - x * sin)
        };
        let (axis_x, axis_y) = match self.billboard {
            ParticleBillboard::Camera => spin(right * half, up * half),
            ParticleBillboard::Flat => spin(Vector3::right() * half, Vector3::forward() * half),
            ParticleBillboard::Velocity => {
                let velocity = self.velocities[i];
                let speed = velocity.magnitude();
                let along = unit(velocity, up);
                let side = unit(Vector3::cross(along, camera_position - self.positions[i]), right);
                (side * half, along * (half + speed * self.stretch * 0.5))
            }
        };
        let c = self.colors[i];
        ParticleQuad {
            center: self.positions[i],
            axis_x,
            axis_y,
            color: [c.as_r_01(), c.as_g_01(), c.as_b_01(), c.as_a_01()],
            uv: self.uv(self.frames[i]),
        }
    }
    fn uv(&self, frame: u32) -> [f32; 4] {
        let Some(sheet) = self.sheet else { return [0.0, 0.0, 1.0, 1.0] };
        let (columns, rows) = (sheet.columns.max(1), sheet.rows.max(1));
        let frame = frame % sheet.frame_count();
        let (column, row) = ((frame % columns) as f32, (frame / columns) as f32);
        let (w, h) = (1.0 / columns as f32, 1.0 / rows as f32);
        [column * w, row * h, (column + 1.0) * w, (row + 1.0) * h]
    }
}
/// `v` scaled to length 1, or `fallback` when it is too short to have a direction.
fn unit(v: Vector3, fallback: Vector3) -> Vector3 {
    let length = v.magnitude();
    if length > 1e-5 { v / length } else { fallback }
}
