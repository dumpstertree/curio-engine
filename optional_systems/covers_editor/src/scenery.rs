//! What the cover designer's view shows beside the cover: the ground, and a figure for scale.
use covers_core::Cover;
use curio_editor_api::{DrawnMesh, GpuTexture, MeshData, Vertex};
use std::sync::Arc;

/// Objects from here on are not layers, so a click on them chooses nothing.
pub const SCENERY: usize = 1_000_000;
// the most squares the ground is drawn in along a side
const MOST: usize = 160;

pub fn drawn(object: usize, mesh: Arc<MeshData>, at: [f32; 3], colour: [f32; 3], texture: Option<GpuTexture>) -> DrawnMesh {
    DrawnMesh {
        object,
        mesh,
        matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [at[0], at[1], at[2], 1.0]],
        tint: [colour[0], colour[1], colour[2], 1.0],
        texture,
        lit: true,
        vegetation: None,
    }
}

/// The ground from `lo` to `hi`, up and down as it goes.
pub fn ground(cover: &Cover, lo: [f32; 2], hi: [f32; 2]) -> MeshData {
    let count = [0, 1].map(|i| ((hi[i] - lo[i]).ceil() as usize).clamp(1, MOST));
    let mut mesh = MeshData::default();
    for v in 0..=count[1] {
        for u in 0..=count[0] {
            let uv = [u as f32 / count[0] as f32, v as f32 / count[1] as f32];
            let at = [0, 1].map(|i| lo[i] + (hi[i] - lo[i]) * uv[i]);
            mesh.vertices.push(Vertex {
                position: [at[0], cover.ground_at(at), at[1]],
                normal: cover.ground_normal(at),
                uv,
            });
            if u < count[0] && v < count[1] {
                let (a, b) = ((v * (count[0] + 1) + u) as u32, ((v + 1) * (count[0] + 1) + u) as u32);
                mesh.indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
    }
    mesh
}

fn quad(mesh: &mut MeshData, corners: [[f32; 3]; 4], normal: [f32; 3]) {
    let first = mesh.vertices.len() as u32;
    mesh.vertices
        .extend(corners.map(|position| Vertex { position, normal, uv: [0.5, 0.5] }));
    mesh.indices
        .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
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

/// A plain figure 1.75 m tall, standing at `at`.
pub fn figure(at: [f32; 3]) -> DrawnMesh {
    let mut mesh = MeshData::default();
    cuboid(&mut mesh, [-0.18, 0.0, -0.1], [-0.02, 0.85, 0.1]);
    cuboid(&mut mesh, [0.02, 0.0, -0.1], [0.18, 0.85, 0.1]);
    cuboid(&mut mesh, [-0.22, 0.85, -0.12], [0.22, 1.5, 0.12]);
    cuboid(&mut mesh, [-0.1, 1.53, -0.1], [0.1, 1.75, 0.1]);
    drawn(SCENERY, Arc::new(mesh), at, [0.55, 0.5, 0.6], None)
}

/// A flat plate under a single element, `half` across each way.
pub fn plate(half: f32, colour: [f32; 3]) -> DrawnMesh {
    let mut mesh = MeshData::default();
    quad(&mut mesh, [[-half, 0.0, half], [half, 0.0, half], [half, 0.0, -half], [-half, 0.0, -half]], [0.0, 1.0, 0.0]);
    drawn(SCENERY, Arc::new(mesh), [0.0; 3], colour, None)
}
