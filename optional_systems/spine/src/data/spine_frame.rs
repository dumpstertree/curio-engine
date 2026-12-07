use crate::SpineMesh;

/// Every attachment drawn on one baked frame, in the skeleton's draw order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SpineFrame {
    meshes: Vec<SpineMesh>,
}

impl SpineFrame {
    pub fn new(meshes: Vec<SpineMesh>) -> SpineFrame {
        SpineFrame { meshes }
    }
    pub fn meshes(&self) -> &[SpineMesh] {
        &self.meshes
    }
    /// `[min_x, min_y, max_x, max_y]` of every vertex, or None for an empty frame.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        let mut bounds: Option<[f32; 4]> = None;
        for position in self.meshes.iter().flat_map(|mesh| mesh.positions.iter()) {
            let [x, y, _] = *position;
            bounds = Some(match bounds {
                None => [x, y, x, y],
                Some([min_x, min_y, max_x, max_y]) => [min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y)],
            });
        }
        bounds
    }
}
