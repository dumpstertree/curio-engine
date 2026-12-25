use design_core::ModelMesh;
use design_core::maths::{V3, cross, norm_or, sub};

/// The front of a wall's own mesh, for a surface to lie on whatever its shape. Positions are metres along the face, up it
/// from its foot, and out in front of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skin {
    /// Counter-clockwise from the side they face, looked at with along to the right.
    pub triangles: Vec<[V3; 3]>,
    /// The outline of each of the mesh's own bricks or stones, along and up, for `follows` to go by. Without them it acts as
    /// `none`.
    pub pieces: Vec<Vec<[f32; 2]>>,
}

impl Skin {
    /// A model that looks along +z, x to its right. Its left lowest corner is moved to the face's foot.
    pub fn from_model(model: &ModelMesh) -> Skin {
        let low = |i: usize| {
            model
                .vertices
                .iter()
                .map(|v| v.position[i])
                .fold(f32::MAX, f32::min)
        };
        let (x, y) = (low(0), low(1));
        let corner = |i: &u32| {
            model
                .vertices
                .get(*i as usize)
                .map(|v| [v.position[0] - x, v.position[1] - y, v.position[2]])
        };
        Skin {
            triangles: model
                .triangles
                .iter()
                .filter_map(|([a, b, c], _)| Some([corner(a)?, corner(b)?, corner(c)?]))
                .collect(),
            pieces: vec![],
        }
    }

    /// How far it goes along and up.
    pub fn size(&self) -> [f32; 2] {
        [0, 1].map(|i| {
            self.triangles
                .iter()
                .flatten()
                .map(|p| p[i])
                .fold(0.0, f32::max)
        })
    }

    pub(crate) fn normal(triangle: &[V3; 3]) -> V3 {
        norm_or(cross(sub(triangle[1], triangle[0]), sub(triangle[2], triangle[0])), [0.0, 0.0, 1.0])
    }
}
