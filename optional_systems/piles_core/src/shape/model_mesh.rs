use crate::shape::face::{Face, NO_PART};
use crate::shape::solid::Solid;
use crate::{ModelVertex, Picture};

/// One of the artist's own models as plain data, for a `model` piece. Its own normals are not needed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelMesh {
    pub vertices: Vec<ModelVertex>,
    /// Three corners, counter-clockwise from the front, and which of `pictures` it is drawn with.
    pub triangles: Vec<([u32; 3], u16)>,
    /// One pixel is a plain colour.
    pub pictures: Vec<Picture>,
}

impl ModelMesh {
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    // its longest side made 1 and its middle the origin
    pub(crate) fn solid(&self, flat_shaded: bool) -> Solid {
        let mut solid = Solid {
            points: self.vertices.iter().map(|v| v.position).collect(),
            edge: vec![0.0; self.vertices.len()],
            uv: self.vertices.iter().map(|v| v.uv).collect(),
            faces: self
                .triangles
                .iter()
                .filter(|(corners, _)| corners.iter().all(|c| (*c as usize) < self.vertices.len()))
                .map(|(corners, picture)| Face {
                    corners: *corners,
                    part: NO_PART,
                    smooth: !flat_shaded,
                    picture: Some(*picture),
                })
                .collect(),
            ..Default::default()
        };
        let (lo, hi) = solid.bounds();
        let longest = [0, 1, 2]
            .map(|i| hi[i] - lo[i])
            .into_iter()
            .fold(0.0, f32::max);
        let fits = if longest > 1e-6 { 1.0 / longest } else { 1.0 };
        solid.stretch([fits; 3]);
        solid.centre();
        solid
    }
}
