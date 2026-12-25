use curio_editor_api::{MeshData, Vertex};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// The meshes things are shown as in 3D, one unit wide: a plain shape, or the `.glb` the file names.
pub struct Models {
    plain: Arc<MeshData>,
    read: HashMap<String, Option<Arc<MeshData>>>,
}

impl Default for Models {
    fn default() -> Models {
        Models { plain: Arc::new(plain()), read: HashMap::new() }
    }
}

impl Models {
    /// The plain shape too when `name` cannot be read.
    pub fn get(&mut self, project: &Path, name: &str) -> Arc<MeshData> {
        if name.is_empty() {
            return self.plain.clone();
        }
        self.read
            .entry(name.to_string())
            .or_insert_with(|| {
                let bits = std::fs::read(project.join(name))
                    .or_else(|_| std::fs::read(project.join("assets").join(name)))
                    .ok()?;
                read(&bits).map(Arc::new)
            })
            .clone()
            .unwrap_or(self.plain.clone())
    }

    /// Reads the files again the next time they are needed.
    pub fn forget(&mut self) {
        self.read.clear();
    }
}

fn add_face(mesh: &mut MeshData, corners: &[[f32; 3]]) {
    let side = |i: usize| [0, 1, 2].map(|k| corners[i][k] - corners[0][k]);
    let (a, b) = (side(1), side(2));
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    let first = mesh.vertices.len() as u32;
    mesh.vertices.extend(
        corners
            .iter()
            .map(|p| Vertex { position: *p, normal: n.map(|x| x / l), uv: [0.5; 2] }),
    );
    for i in 1..corners.len() as u32 - 1 {
        mesh.indices.extend([first, first + i, first + i + 1]);
    }
}

// a block whose front comes to a point toward +z, so it shows which way it faces
fn plain() -> MeshData {
    let outline = [[-0.35, -0.5], [-0.5, 0.05], [0.0, 0.5], [0.5, 0.05], [0.35, -0.5]];
    let mut mesh = MeshData::default();
    let at = |i: usize, y: f32| [outline[i % 5][0], y, outline[i % 5][1]];
    add_face(&mut mesh, &[0, 1, 2, 3, 4].map(|i| at(i, 1.0)));
    for i in 0..5 {
        add_face(&mut mesh, &[at(i, 1.0), at(i, 0.0), at(i + 1, 0.0), at(i + 1, 1.0)]);
    }
    mesh
}

/// Every mesh of the file's scene as one, standing on its lowest point and one unit wide.
fn read(bits: &[u8]) -> Option<MeshData> {
    let (gltf, buffers, _) = gltf::import_slice(bits).ok()?;
    let mut mesh = MeshData::default();
    let scene = gltf.default_scene().or(gltf.scenes().next())?;
    let mut nodes: Vec<(gltf::Node, [[f32; 4]; 4])> = scene
        .nodes()
        .map(|x| {
            let matrix = x.transform().matrix();
            (x, matrix)
        })
        .collect();
    while let Some((node, matrix)) = nodes.pop() {
        for part in node.mesh().iter().flat_map(|x| x.primitives()) {
            let reader = part.reader(|x| buffers.get(x.index()).map(|x| x.0.as_slice()));
            let Some(positions) = reader.read_positions() else { continue };
            let corners: Vec<[f32; 3]> = positions
                .map(|p| [0, 1, 2].map(|k| (0..3).map(|c| matrix[c][k] * p[c]).sum::<f32>() + matrix[3][k]))
                .collect();
            let indices: Vec<u32> = match reader.read_indices() {
                Some(x) => x.into_u32().collect(),
                None => (0..corners.len() as u32).collect(),
            };
            for t in indices.as_chunks::<3>().0 {
                if let (Some(a), Some(b), Some(c)) = (corners.get(t[0] as usize), corners.get(t[1] as usize), corners.get(t[2] as usize)) {
                    add_face(&mut mesh, &[*a, *b, *c]);
                }
            }
        }
        for child in node.children() {
            let own = child.transform().matrix();
            let joined = [0, 1, 2, 3].map(|c| [0, 1, 2, 3].map(|r| (0..4).map(|k| matrix[k][r] * own[c][k]).sum()));
            nodes.push((child, joined));
        }
    }
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in &mesh.vertices {
        for k in 0..3 {
            low[k] = low[k].min(v.position[k]);
            high[k] = high[k].max(v.position[k]);
        }
    }
    let wide = (high[0] - low[0]).max(high[2] - low[2]);
    if mesh.indices.is_empty() || !wide.is_finite() || wide <= 0.0 {
        return None;
    }
    for v in &mut mesh.vertices {
        v.position = [(v.position[0] - (low[0] + high[0]) / 2.0) / wide, (v.position[1] - low[1]) / wide, (v.position[2] - (low[2] + high[2]) / 2.0) / wide];
    }
    Some(mesh)
}
