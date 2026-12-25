//! Making a piece's solid from its design.
use crate::shape::model_solid::solid;
use crate::shape::rolls::Rolls;
use crate::shape::simple::{block, disc, rod, stone};
use crate::shape::solid::Solid;
use crate::{ModelMesh, PieceFile, Setting, ShapeType};
use design_core::maths::{V3, add, mul, rotate};

/// The solid of `piece` as `rolls` has it, cut `detail` (0 to 1) as finely as the full pile's, and the name of the
/// model it is, if one.
pub fn make(piece: &PieceFile, rolls: &Rolls, detail: f32, models: &[(String, ModelMesh)]) -> (Solid, Option<String>) {
    match piece.shape {
        ShapeType::Parts => (parts(piece, rolls, detail), None),
        ShapeType::Model => match pick(piece, rolls, models) {
            Some((name, model)) => {
                let mut solid = solid(model, piece.toggle("flat_shaded"));
                solid.stretch([1.0, rolls.value(piece, "tall"), rolls.value(piece, "wide")]);
                (solid, Some(name.clone()))
            }
            // a plain block stands in for a model that is not there
            None => (block(&PieceFile::new("stand_in", ShapeType::Block), rolls, detail), None),
        },
        _ => (simple(piece, rolls, detail), None),
    }
}

fn simple(piece: &PieceFile, rolls: &Rolls, detail: f32) -> Solid {
    let mut solid = match piece.shape {
        ShapeType::Block => block(piece, rolls, detail),
        ShapeType::Rod => rod(piece, rolls, detail),
        ShapeType::Disc => disc(piece, rolls, detail),
        _ => stone(piece, rolls, detail),
    };
    let smooth = !piece.toggle("flat_shaded");
    for face in &mut solid.faces {
        face.smooth = smooth;
    }
    solid.centre();
    // measured by where it was made, so its middle is its own origin
    solid.offset = [0.0; 3];
    solid.scale = [1.0; 3];
    solid
}

fn pick<'a>(piece: &PieceFile, rolls: &Rolls, models: &'a [(String, ModelMesh)]) -> Option<&'a (String, ModelMesh)> {
    let Setting::Weights(list) = piece.get("models") else { return None };
    let known: Vec<(&(String, ModelMesh), f32)> = list
        .iter()
        .filter_map(|(name, weight)| Some((models.iter().find(|x| x.0 == *name && !x.1.is_empty())?, *weight)))
        .collect();
    let total: f32 = known.iter().map(|x| x.1).sum();
    let mut at = rolls.rng("model").unit() * total;
    for (model, weight) in &known {
        at -= weight;
        if at < 0.0 {
            return Some(model);
        }
    }
    known.first().map(|x| x.0)
}

/// `v` turned round x, then y, then z.
pub fn turned(v: V3, degrees: V3) -> V3 {
    let v = rotate(v, [1.0, 0.0, 0.0], degrees[0]);
    let v = rotate(v, [0.0, 1.0, 0.0], degrees[1]);
    rotate(v, [0.0, 0.0, 1.0], degrees[2])
}

fn parts(piece: &PieceFile, rolls: &Rolls, detail: f32) -> Solid {
    let mut out = Solid::default();
    for (n, part) in piece.parts.iter().enumerate().filter(|(_, x)| x.on) {
        let own = rolls.part(&part.id);
        let size = own.value(part, "size");
        // too small to see where the shapes are cut this coarse
        if size < 0.06 * (0.5 - detail) {
            continue;
        }
        let repeat = part.number("repeat") as usize;
        let grows = match part.get("repeat_size") {
            Setting::Curve(x) => x,
            _ => Default::default(),
        };
        let axis = ["along", "up", "across"]
            .iter()
            .position(|x| *x == part.text("mirror"));
        for i in 0..repeat {
            let step = i as f32;
            let size = size * if repeat > 1 { grows.at(step / (repeat - 1) as f32) } else { 1.0 };
            let at = add(part.vector("at"), mul(part.vector("repeat_step"), step));
            let turn = add(part.vector("turn"), mul(part.vector("repeat_turn"), step));
            for mirrored in [false, true] {
                if mirrored && axis.is_none() {
                    continue;
                }
                // each one its own shape, so two ribs do not break alike
                let one = simple(part, &own.part(&format!("{i} {mirrored}")), detail);
                out.add(&one, n as u16, mirrored, |p| {
                    let mut p = add(turned(mul(p, size), turn), at);
                    if let Some(axis) = axis.filter(|_| mirrored) {
                        p[axis] = -p[axis];
                    }
                    p
                });
            }
        }
    }
    out.stretch([1.0, rolls.value(piece, "tall"), rolls.value(piece, "wide")]);
    out.centre();
    out
}
