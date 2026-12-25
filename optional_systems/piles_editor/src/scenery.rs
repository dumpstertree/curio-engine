//! What the pile designer's view shows around a pile: the ground, a figure for scale, walls, and the heap's outline.
use curio_editor_api::{DrawnMesh, MeshData, Vertex};
use piles_core::{HeapShape, Surface, Surroundings};
use std::sync::Arc;

/// Objects from here on are not pieces, so a click on them picks nothing.
pub const SCENERY: usize = 1_000_000;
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

/// A solid ground with a grid on it, `half` metres each way: metres, or tenths of one round a small pile.
pub fn ground(half: f32, around: &Surroundings) -> Vec<DrawnMesh> {
    let step = if half < 1.2 { 0.1 } else { 1.0 };
    let n = (half / step).ceil() as i32;
    let edge = n as f32 * step;
    let at = |x: f32, z: f32, up: f32| [x, around.ground_at(x, z) + up, z];
    let mut lines = MeshData::default();
    for i in -n..=n {
        let x = i as f32 * step;
        bar(&mut lines, at(x, -edge, 0.0), at(x, edge, 0.0), 0.012 * step.max(0.3));
        bar(&mut lines, at(-edge, x, 0.0), at(edge, x, 0.0), 0.012 * step.max(0.3));
    }
    let mut floor = MeshData::default();
    let low = -0.004 * step;
    quad(&mut floor, [at(-edge, edge, low), at(edge, edge, low), at(edge, -edge, low), at(-edge, -edge, low)], [0.0, 1.0, 0.0]);
    vec![drawn(floor, [0.07, 0.072, 0.077, 1.0], true), drawn(lines, [0.16, 0.17, 0.19, 1.0], false)]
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
pub fn figure(x: f32, around: &Surroundings) -> DrawnMesh {
    let mut mesh = MeshData::default();
    cuboid(&mut mesh, [x - 0.18, 0.0, -0.1], [x - 0.02, 0.85, 0.1]);
    cuboid(&mut mesh, [x + 0.02, 0.0, -0.1], [x + 0.18, 0.85, 0.1]);
    cuboid(&mut mesh, [x - 0.22, 0.85, -0.12], [x + 0.22, 1.5, 0.12]);
    cuboid(&mut mesh, [x - 0.1, 1.53, -0.1], [x + 0.1, 1.75, 0.1]);
    let foot = around.ground_at(x, 0.0);
    for v in &mut mesh.vertices {
        v.position[1] += foot;
    }
    drawn(mesh, [0.55, 0.5, 0.6, 1.0], true)
}

/// The heap's outline and profile, as rings from its edge to its middle.
pub fn heap(heap: &HeapShape, around: &Surroundings) -> DrawnMesh {
    const N: usize = 48;
    let mut mesh = MeshData::default();
    let wide = heap.half[1].max(heap.height) * 0.012;
    let sides: &[f32] = if heap.is_banked() { &[-1.0, 1.0] } else { &[1.0] };
    for side in sides {
        for k in 0..5 {
            let out = 1.0 - k as f32 * 0.24;
            let point = |i: usize| {
                let at = heap.place(out, i as f32 / N as f32, *side);
                // just inside, where rounding could put it past the edge
                let up = heap.limit(heap.place(out * 0.999, i as f32 / N as f32, *side));
                [at[0], around.ground_at(at[0], at[1]) + up + wide * 0.2, at[1]]
            };
            for i in 0..N {
                bar(&mut mesh, point(i), point(i + 1), if k == 0 { wide } else { wide * 0.5 });
            }
        }
    }
    drawn(mesh, [0.95, 0.85, 0.45, 1.0], false)
}

/// The walls the pile lies against.
pub fn walls(walls: &[Surface]) -> Vec<DrawnMesh> {
    walls
        .iter()
        .map(|s| {
            let mut mesh = MeshData::default();
            let o = s.origin;
            let at = |a: f32, b: f32| [0, 1, 2].map(|i| o[i] + s.u[i] * a + s.v[i] * b);
            quad(&mut mesh, [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)], s.normal());
            drawn(mesh, [0.3, 0.29, 0.28, 1.0], true)
        })
        .collect()
}
