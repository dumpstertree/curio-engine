use glam::{Mat4, Vec3};
use rendering_static::ModelAsset;

/// A world-space box grown point by point, for framing the preview camera.
#[derive(Default)]
pub struct PreviewBounds {
    min: Option<Vec3>,
    max: Option<Vec3>,
}
impl PreviewBounds {
    pub fn add_point(&mut self, p: Vec3) {
        self.min = Some(self.min.map_or(p, |m| m.min(p)));
        self.max = Some(self.max.map_or(p, |m| m.max(p)));
    }
    pub fn add_model(&mut self, model: &ModelAsset, matrix: Mat4) {
        for mesh in &model.mesh {
            for vertex in &mesh.verticies {
                self.add_point(matrix.transform_point3(Vec3::from(vertex.position)));
            }
        }
    }
    pub fn get(&self) -> Option<([f32; 3], [f32; 3])> {
        Some((self.min?.to_array(), self.max?.to_array()))
    }
}
