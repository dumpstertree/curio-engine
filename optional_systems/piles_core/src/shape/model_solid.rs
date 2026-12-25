use crate::ModelMesh;
use crate::shape::face::{Face, NO_PART};
use crate::shape::solid::Solid;

/// The model with its longest side made 1 and its middle the origin.
pub fn solid(model: &ModelMesh, flat_shaded: bool) -> Solid {
    let mut solid = Solid {
        points: model.vertices.iter().map(|v| v.position).collect(),
        edge: vec![0.0; model.vertices.len()],
        uv: model.vertices.iter().map(|v| v.uv).collect(),
        faces: model
            .triangles
            .iter()
            .filter(|(corners, _)| corners.iter().all(|c| (*c as usize) < model.vertices.len()))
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
