//! A space in 3D: its ground in the colours of its squares, its shapes as bars over it, and things that stand on it.
use curio_editor_api::egui::{Color32, Rgba};
use curio_editor_api::{DrawnMesh, MeshData, Vertex};
use placement_core::{Item, Shape, Space};
use std::collections::BTreeMap;
use std::sync::Arc;

// more ground squares than this are drawn as fewer, larger ones
const MOST_SQUARES: usize = 60_000;
// the view shows nothing further than 512, so a larger space is drawn smaller
const WIDEST: f32 = 200.0;

/// How much smaller than it is a space is drawn.
pub fn shrink(space: &Space) -> f32 {
    (WIDEST / space.across().max(1e-3)).min(1.0)
}

fn sized(by: f32) -> [[f32; 4]; 4] {
    [[by, 0.0, 0.0, 0.0], [0.0, by, 0.0, 0.0], [0.0, 0.0, by, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

fn drawn(object: usize, mesh: Arc<MeshData>, matrix: [[f32; 4]; 4], colour: Color32, lit: bool) -> DrawnMesh {
    DrawnMesh {
        object,
        mesh,
        matrix,
        tint: Rgba::from(colour).to_array(),
        texture: None,
        lit,
        vegetation: None,
    }
}

fn quad(mesh: &mut MeshData, corners: [[f32; 3]; 4], normal: [f32; 3]) {
    let first = mesh.vertices.len() as u32;
    mesh.vertices
        .extend(corners.map(|position| Vertex { position, normal, uv: [0.5; 2] }));
    mesh.indices
        .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
}

/// The squares, one mesh for each colour, all of them the object `object`.
pub fn ground(space: &Space, object: usize, colour: &dyn Fn(usize) -> Color32) -> Vec<DrawnMesh> {
    let mut step = 1;
    while (space.width / step) * (space.depth / step) > MOST_SQUARES {
        step += 1;
    }
    let mut meshes: BTreeMap<[u8; 4], MeshData> = BTreeMap::new();
    for v in (0..space.depth).step_by(step) {
        for u in (0..space.width).step_by(step) {
            let index = v * space.width + u;
            // colours close to each other share a mesh, or a heat map would be one for each square
            let near = colour(index).to_array().map(|x| x & 0xf0 | 8);
            let place = |u: usize, v: usize| {
                let at = [space.origin[0] + u.min(space.width) as f32 * space.square, space.origin[1] + v.min(space.depth) as f32 * space.square];
                [at[0], space.height_at(at), at[1]]
            };
            let [dx, dz] = space.rise(index);
            let l = (dx * dx + dz * dz + 1.0).sqrt();
            let corners = [place(u, v), place(u, v + step), place(u + step, v + step), place(u + step, v)];
            quad(meshes.entry(near).or_default(), corners, [-dx / l, 1.0 / l, -dz / l]);
        }
    }
    meshes
        .into_iter()
        .map(|([r, g, b, _], mesh)| drawn(object, Arc::new(mesh), sized(shrink(space)), Color32::from_rgb(r, g, b), true))
        .collect()
}

/// A shape's outlines, a little over the ground.
pub fn shape(space: &Space, shape: &Shape, object: usize, colour: Color32) -> DrawnMesh {
    let mut mesh = MeshData::default();
    let width = (space.across() * 0.002).max(space.square * 0.05);
    let mut bar = |a: [f32; 2], b: [f32; 2]| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = d[0].hypot(d[1]).max(1e-6);
        // in steps, to follow the ground
        let steps = ((l / space.square / 2.0).ceil() as usize).clamp(1, 200);
        let s = [-d[1] / l * width, d[0] / l * width];
        let at = |i: usize, side: f32| {
            let t = i as f32 / steps as f32;
            let p = [a[0] + d[0] * t, a[1] + d[1] * t];
            [p[0] + s[0] * side, space.height_at(p) + width * 2.0, p[1] + s[1] * side]
        };
        for i in 0..steps {
            let c = [at(i, 1.0), at(i + 1, 1.0), at(i + 1, -1.0), at(i, -1.0)];
            quad(&mut mesh, c, [0.0, 1.0, 0.0]);
            quad(&mut mesh, [c[0], c[3], c[2], c[1]], [0.0, -1.0, 0.0]);
        }
    };
    for [x, z, radius] in &shape.points {
        let r = radius.max(space.square * 0.4);
        let on = |i: usize| {
            let a = i as f32 / 20.0 * std::f32::consts::TAU;
            [x + a.cos() * r, z + a.sin() * r]
        };
        (0..20).for_each(|i| bar(on(i), on(i + 1)));
    }
    for line in &shape.lines {
        line.windows(2).for_each(|w| bar(w[0], w[1]));
    }
    for area in &shape.areas {
        (0..area.len()).for_each(|i| bar(area[i], area[(i + 1) % area.len()]));
    }
    drawn(object, Arc::new(mesh), sized(shrink(space)), colour, false)
}

/// A placed thing as `mesh`, which is one unit wide and faces +z.
pub fn thing(item: &Item, object: usize, mesh: Arc<MeshData>, size: f32, colour: Color32, shrink: f32) -> DrawnMesh {
    let (sin, cos) = item.turn.to_radians().sin_cos();
    let s = size * item.scale * shrink;
    let [x, y, z] = item.position.map(|x| x * shrink);
    let matrix = [[cos * s, 0.0, -sin * s, 0.0], [0.0, s, 0.0, 0.0], [sin * s, 0.0, cos * s, 0.0], [x, y, z, 1.0]];
    drawn(object, mesh, matrix, colour, true)
}
