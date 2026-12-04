//! Click selection for the composition viewport: a ray against the triangles of every `.glb` the
//! composition draws. The engine draws the scene (`preview/`); this only reads the same files for their geometry.

use crate::prefab_transforms::{RenderEntry, RendererKind};
use glam::{Mat4, Vec3};
use std::collections::HashMap;

pub struct PrefabPicker {
    /// each `.glb`'s triangles in its own space, by absolute path
    mesh_cache: HashMap<String, Vec<[Vec3; 3]>>,
    signature: String,
    /// world-space triangles with the object path that drew them
    triangles: Vec<(Vec<usize>, [Vec3; 3])>,
}

impl PrefabPicker {
    pub fn new() -> PrefabPicker {
        PrefabPicker {
            mesh_cache: HashMap::new(),
            signature: String::new(),
            triangles: Vec::new(),
        }
    }

    /// Rebuilds the world-space triangles when the entries changed since the last call.
    pub fn sync(&mut self, entries: &[RenderEntry]) {
        let signature: String = entries
            .iter()
            .map(|e| format!("{:?}|{}|{:?}\n", e.path, e.asset_abs_path, e.world_matrix.to_cols_array()))
            .collect();
        if signature == self.signature {
            return;
        }
        self.signature = signature;
        self.triangles.clear();
        for entry in entries
            .iter()
            .filter(|e| e.renderer_kind == RendererKind::Static)
        {
            if !self.mesh_cache.contains_key(&entry.asset_abs_path) {
                let triangles = std::fs::read(&entry.asset_abs_path)
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| load_triangles(&bytes))
                    .unwrap_or_default();
                self.mesh_cache
                    .insert(entry.asset_abs_path.clone(), triangles);
            }
            for tri in &self.mesh_cache[&entry.asset_abs_path] {
                let world = tri.map(|p| entry.world_matrix.transform_point3(p));
                self.triangles.push((entry.path.clone(), world));
            }
        }
    }

    /// Forgets cached geometry, so changed `.glb` files are read again.
    pub fn clear_cache(&mut self) {
        self.mesh_cache.clear();
        self.signature.clear();
    }

    /// The path of the nearest object hit by the world-space ray.
    pub fn pick(&self, origin: Vec3, dir: Vec3) -> Option<Vec<usize>> {
        let mut best: Option<(f32, &Vec<usize>)> = None;
        for (path, [a, b, c]) in &self.triangles {
            if let Some(t) = ray_triangle(origin, dir, *a, *b, *c) {
                if best.is_none_or(|(best_t, _)| t < best_t) {
                    best = Some((t, path));
                }
            }
        }
        best.map(|(_, path)| path.clone())
    }
}

fn load_triangles(bytes: &[u8]) -> Result<Vec<[Vec3; 3]>, String> {
    let (document, buffers, _images) = gltf::import_slice(bytes).map_err(|e| format!("Failed to parse GLB: {e}"))?;
    let mut triangles = Vec::new();

    fn walk(node: gltf::Node, parent: Mat4, buffers: &[gltf::buffer::Data], triangles: &mut Vec<[Vec3; 3]>) {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            for primitive in mesh
                .primitives()
                .filter(|p| p.mode() == gltf::mesh::Mode::Triangles)
            {
                let reader = primitive.reader(|b| Some(&buffers[b.index()]));
                let Some(positions) = reader.read_positions() else { continue };
                let positions: Vec<Vec3> = positions
                    .map(|p| world.transform_point3(Vec3::from(p)))
                    .collect();
                let indices: Vec<u32> = match reader.read_indices() {
                    Some(indices) => indices.into_u32().collect(),
                    None => (0..positions.len() as u32).collect(),
                };
                for [i0, i1, i2] in indices.as_chunks::<3>().0 {
                    let get = |i: &u32| positions.get(*i as usize).copied();
                    if let (Some(a), Some(b), Some(c)) = (get(i0), get(i1), get(i2)) {
                        triangles.push([a, b, c]);
                    }
                }
            }
        }
        for child in node.children() {
            walk(child, world, buffers, triangles);
        }
    }

    for scene in document.scenes() {
        for node in scene.nodes() {
            walk(node, Mat4::IDENTITY, &buffers, &mut triangles);
        }
    }
    Ok(triangles)
}

// Moller-Trumbore; the distance along `dir` to the hit
fn ray_triangle(origin: Vec3, dir: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    const EPS: f32 = 1e-6;
    let edge1 = b - a;
    let edge2 = c - a;
    let h = dir.cross(edge2);
    let det = edge1.dot(h);
    if det.abs() < EPS {
        return None;
    }
    let f = 1.0 / det;
    let s = origin - a;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(edge1);
    let v = f * dir.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f * edge2.dot(q);
    (t > EPS).then_some(t)
}
