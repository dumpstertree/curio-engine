//! What the surface designer's view shows beside the surface: a figure for scale, and the mesh it lies over.
use curio_editor_api::{DrawnMesh, GpuTexture, MeshData, Vertex};
use std::sync::Arc;
use surfaces_core::{Face, Skin};

pub fn drawn(object: usize, mesh: Arc<MeshData>, at: [f32; 3], colour: [f32; 3], texture: Option<GpuTexture>, lit: bool) -> DrawnMesh {
    DrawnMesh {
        object,
        mesh,
        matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [at[0], at[1], at[2], 1.0]],
        tint: [colour[0], colour[1], colour[2], 1.0],
        texture,
        lit,
        vegetation: None,
    }
}

/// The surface itself is object 0, and scenery this.
pub const SCENERY: usize = 1;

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
    drawn(SCENERY, Arc::new(mesh), at, [0.55, 0.5, 0.6], None, true)
}

/// The mesh of a wall that has one of its own.
pub fn wall(face: &Face, skin: &Skin) -> MeshData {
    let mut mesh = MeshData::default();
    for t in &skin.triangles {
        let corners = t.map(|p| face.place(p[0], p[1], p[2]));
        let d = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| b[i] - a[i]);
        let normal = design_core::maths::norm(design_core::maths::cross(d(corners[0], corners[1]), d(corners[0], corners[2])));
        let first = mesh.vertices.len() as u32;
        mesh.vertices
            .extend(corners.map(|position| Vertex { position, normal, uv: [0.5; 2] }));
        mesh.indices.extend([first, first + 1, first + 2]);
    }
    mesh
}
