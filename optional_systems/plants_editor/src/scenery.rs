//! What the plant designer's view shows around a plant: the ground, a figure for scale, the crown's outline and the
//! climbers' test corner.
use curio_editor_api::{DrawnMesh, MeshData, Vertex};
use plants_core::{Crown, Surface};
use std::sync::Arc;

/// Objects past the plant's layers, so a click on them picks nothing.
pub const SCENERY: usize = 10_000;
const IDENTITY: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

fn drawn(mesh: MeshData, tint: [f32; 4], lit: bool) -> DrawnMesh {
    DrawnMesh {
        object: SCENERY,
        mesh: Arc::new(mesh),
        matrix: IDENTITY,
        tint,
        texture: None,
        lit,
        vegetation: None,
    }
}

fn quad(mesh: &mut MeshData, corners: [[f32; 3]; 4], normal: [f32; 3]) {
    let first = mesh.vertices.len() as u32;
    mesh.vertices
        .extend(corners.map(|position| Vertex { position, normal, uv: [0.5, 0.5] }));
    mesh.indices
        .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
}

// a thin flat bar from `a` to `b` facing up, seen from above and below
fn bar(mesh: &mut MeshData, a: [f32; 3], b: [f32; 3], width: f32) {
    let d = [b[0] - a[0], b[2] - a[2]];
    let l = d[0].hypot(d[1]).max(1e-6);
    let s = [-d[1] / l * width * 0.5, d[0] / l * width * 0.5];
    let c = [[a[0] + s[0], a[1], a[2] + s[1]], [b[0] + s[0], b[1], b[2] + s[1]], [b[0] - s[0], b[1], b[2] - s[1]], [a[0] - s[0], a[1], a[2] - s[1]]];
    quad(mesh, c, [0.0, 1.0, 0.0]);
    quad(mesh, [c[0], c[3], c[2], c[1]], [0.0, -1.0, 0.0]);
}

/// A grid of metres on the ground, `half` metres each way.
pub fn ground(half: f32) -> DrawnMesh {
    let mut mesh = MeshData::default();
    let n = half.ceil() as i32;
    for i in -n..=n {
        let x = i as f32;
        bar(&mut mesh, [x, 0.0, -n as f32], [x, 0.0, n as f32], 0.015);
        bar(&mut mesh, [-n as f32, 0.0, x], [n as f32, 0.0, x], 0.015);
    }
    drawn(mesh, [0.4, 0.42, 0.45, 1.0], false)
}

// a box from `lo` to `hi`, all six sides
fn cuboid(mesh: &mut MeshData, lo: [f32; 3], hi: [f32; 3]) {
    let p = |x: usize, y: usize, z: usize| [if x == 0 { lo[0] } else { hi[0] }, if y == 0 { lo[1] } else { hi[1] }, if z == 0 { lo[2] } else { hi[2] }];
    quad(mesh, [p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)], [0.0, 0.0, 1.0]);
    quad(mesh, [p(1, 0, 0), p(0, 0, 0), p(0, 1, 0), p(1, 1, 0)], [0.0, 0.0, -1.0]);
    quad(mesh, [p(1, 0, 1), p(1, 0, 0), p(1, 1, 0), p(1, 1, 1)], [1.0, 0.0, 0.0]);
    quad(mesh, [p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)], [-1.0, 0.0, 0.0]);
    quad(mesh, [p(0, 1, 1), p(1, 1, 1), p(1, 1, 0), p(0, 1, 0)], [0.0, 1.0, 0.0]);
    quad(mesh, [p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)], [0.0, -1.0, 0.0]);
}

/// A plain figure 1.75 m tall, standing `x` metres to the side.
pub fn figure(x: f32) -> DrawnMesh {
    let mut mesh = MeshData::default();
    cuboid(&mut mesh, [x - 0.08 - 0.1, 0.0, -0.1], [x - 0.02, 0.85, 0.1]);
    cuboid(&mut mesh, [x + 0.02, 0.0, -0.1], [x + 0.18, 0.85, 0.1]);
    cuboid(&mut mesh, [x - 0.22, 0.85, -0.12], [x + 0.22, 1.5, 0.12]);
    cuboid(&mut mesh, [x - 0.1, 1.53, -0.1], [x + 0.1, 1.75, 0.1]);
    drawn(mesh, [0.55, 0.5, 0.6, 1.0], true)
}

/// Rings round the crown's outline at several heights.
pub fn crown(crown: &Crown, scale: f32) -> DrawnMesh {
    let mut mesh = MeshData::default();
    for k in 0..=8 {
        let u = k as f32 / 8.0;
        let y = crown.base + crown.height * u;
        let r = crown.width * 0.5 * crown.profile(u);
        let [ax, az] = crown.axis(y);
        if r < 0.01 {
            continue;
        }
        let point = |i: usize| {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            [(ax + a.cos() * r) * scale, y * scale, (az + a.sin() * r) * scale]
        };
        for i in 0..32 {
            bar(&mut mesh, point(i), point(i + 1), 0.025 * scale);
        }
    }
    drawn(mesh, [0.95, 0.85, 0.45, 1.0], false)
}

/// The walls, floor and ceiling a climber is shown on.
pub fn corner(surfaces: &[Surface]) -> Vec<DrawnMesh> {
    surfaces
        .iter()
        .map(|s| {
            let mut mesh = MeshData::default();
            let o = s.origin;
            let at = |a: f32, b: f32| [o[0] + s.u[0] * a + s.v[0] * b, o[1] + s.u[1] * a + s.v[1] * b, o[2] + s.u[2] * a + s.v[2] * b];
            quad(&mut mesh, [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)], s.normal());
            drawn(mesh, [0.55, 0.53, 0.5, 1.0], true)
        })
        .collect()
}
