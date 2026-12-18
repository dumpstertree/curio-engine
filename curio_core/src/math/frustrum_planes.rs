use crate::{Matrix4x4, Vector3};

/// The six planes of a camera's view volume, taken from its view-projection matrix (wgpu clip space, depth 0..1).
/// Each plane is `[nx, ny, nz, d]`, with the inside where `n . p + d >= 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrustrumPlanes {
    planes: [[f32; 4]; 6],
}
impl FrustrumPlanes {
    pub fn from_view_proj(view_proj: [[f32; 4]; 4]) -> FrustrumPlanes {
        // the matrix is column-major, so row i is m[0][i], m[1][i], m[2][i], m[3][i]
        let row = |i: usize| [view_proj[0][i], view_proj[1][i], view_proj[2][i], view_proj[3][i]];
        let (r0, r1, r2, r3) = (row(0), row(1), row(2), row(3));
        let add = |a: [f32; 4], b: [f32; 4]| [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]];
        let sub = |a: [f32; 4], b: [f32; 4]| [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
        FrustrumPlanes {
            planes: [add(r3, r0), sub(r3, r0), add(r3, r1), sub(r3, r1), r2, sub(r3, r2)],
        }
    }

    /// Whether a box given in a model's local space, placed by `model`, may be visible: false only when it lies wholly outside one plane.
    pub fn intersects_aabb(&self, local_min: Vector3, local_max: Vector3, model: &Matrix4x4) -> bool {
        let m = &model.model;
        let center = [(local_min.x + local_max.x) * 0.5, (local_min.y + local_max.y) * 0.5, (local_min.z + local_max.z) * 0.5];
        let half = [(local_max.x - local_min.x) * 0.5, (local_max.y - local_min.y) * 0.5, (local_max.z - local_min.z) * 0.5];

        // the transformed box's world center and half extents (Arvo's method)
        let mut world_center = [0.0; 3];
        let mut world_half = [0.0; 3];
        for i in 0..3 {
            world_center[i] = m[3][i] + m[0][i] * center[0] + m[1][i] * center[1] + m[2][i] * center[2];
            world_half[i] = m[0][i].abs() * half[0] + m[1][i].abs() * half[1] + m[2][i].abs() * half[2];
        }

        for p in &self.planes {
            let distance = p[0] * world_center[0] + p[1] * world_center[1] + p[2] * world_center[2] + p[3];
            let radius = p[0].abs() * world_half[0] + p[1].abs() * world_half[1] + p[2].abs() * world_half[2];
            if distance < -radius {
                return false;
            }
        }
        true
    }

    /// Whether a world-space sphere may be visible: false only when it lies wholly outside one plane.
    pub fn intersects_sphere(&self, center: Vector3, radius: f32) -> bool {
        // the planes are not normalized, so the radius is scaled by each normal's length
        self.planes.iter().all(|p| {
            let length = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            p[0] * center.x + p[1] * center.y + p[2] * center.z + p[3] >= -radius * length
        })
    }
}
