use crate::data::mesh::Vertex;
use egui_wgpu::wgpu::{BufferAddress, VertexAttribute, VertexBufferLayout, VertexFormat, VertexStepMode};
use std::collections::HashMap;

/// The painterly shader's per-vertex stroke data, built once per mesh from its second UV set (`uv1`, glTF TEXCOORD_1).
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable, PartialEq)]
pub struct PaintVertex {
    /// Object-space direction in which UV2's U grows, the stroke's long axis; zero where the mesh has no UV2, so strokes take a random direction.
    pub direction: [f32; 3],
    /// UV2 units per surface unit along U and V, divided by the mesh's geometric mean (1 is typical for the mesh).
    pub stretch: [f32; 2],
}

const ATTRIBUTES: [VertexAttribute; 2] = [
    VertexAttribute {
        offset: 0,
        shader_location: 10,
        format: VertexFormat::Float32x3,
    },
    VertexAttribute {
        offset: 12,
        shader_location: 11,
        format: VertexFormat::Float32x2,
    },
];
const SMOOTHING_PASSES: usize = 2;
// positions closer than this weld into one point when smoothing across UV seams
const WELD_STEP: f32 = 1.0e-4;

impl PaintVertex {
    pub fn desc() -> VertexBufferLayout<'static> {
        VertexBufferLayout {
            array_stride: std::mem::size_of::<PaintVertex>() as BufferAddress,
            step_mode: VertexStepMode::Vertex,
            attributes: &ATTRIBUTES,
        }
    }

    /// Direction and stretch per vertex: area-weighted per triangle, then welded by position and smoothed twice so UV seams do not jump.
    pub fn bake(vertices: &[Vertex], indices: &[u32]) -> Vec<PaintVertex> {
        let count = vertices.len();
        let mut direction = vec![[0.0f32; 3]; count];
        let mut log_stretch = vec![[0.0f32; 2]; count];
        let mut weight = vec![0.0f32; count];

        for tri in indices.as_chunks::<3>().0 {
            let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            if a >= count || b >= count || c >= count {
                continue;
            }
            let (p0, p1, p2) = (vertices[a].position, vertices[b].position, vertices[c].position);
            let (t0, t1, t2) = (vertices[a].uv1, vertices[b].uv1, vertices[c].uv1);
            let (e1, e2) = (sub(p1, p0), sub(p2, p0));
            let (du1, dv1, du2, dv2) = (t1[0] - t0[0], t1[1] - t0[1], t2[0] - t0[0], t2[1] - t0[1]);
            let det = du1 * dv2 - du2 * dv1;
            let area = length(cross(e1, e2)) * 0.5;
            if det.abs() < 1.0e-12 || area < 1.0e-12 {
                continue;
            }
            // surface change per unit of U and of V
            let along_u = scale(sub(scale(e1, dv2), scale(e2, dv1)), 1.0 / det);
            let along_v = scale(sub(scale(e2, du1), scale(e1, du2)), 1.0 / det);
            let (len_u, len_v) = (length(along_u), length(along_v));
            if len_u < 1.0e-12 || len_v < 1.0e-12 {
                continue;
            }
            let dir = scale(along_u, 1.0 / len_u);
            for v in [a, b, c] {
                direction[v] = add_line(direction[v], dir, area);
                log_stretch[v][0] += -len_u.ln() * area;
                log_stretch[v][1] += -len_v.ln() * area;
                weight[v] += area;
            }
        }
        for v in 0..count {
            if weight[v] > 0.0 {
                log_stretch[v] = [log_stretch[v][0] / weight[v], log_stretch[v][1] / weight[v]];
            }
        }

        // 1 is the mesh's geometric mean, so a uniformly scaled UV layout gives unit stretch
        let with_data: Vec<usize> = (0..count).filter(|&v| weight[v] > 0.0).collect();
        if !with_data.is_empty() {
            let n = with_data.len() as f32;
            let mean_u = with_data.iter().map(|&v| log_stretch[v][0]).sum::<f32>() / n;
            let mean_v = with_data.iter().map(|&v| log_stretch[v][1]).sum::<f32>() / n;
            for &v in &with_data {
                log_stretch[v][0] -= mean_u;
                log_stretch[v][1] -= mean_v;
            }
        }

        let (welded, point_count) = weld(vertices);
        let neighbours = neighbours(indices, &welded, point_count);
        let mut point_dir = vec![[0.0f32; 3]; point_count];
        let mut point_log = vec![[0.0f32; 2]; point_count];
        let mut point_weight = vec![0.0f32; point_count];
        for v in 0..count {
            if weight[v] > 0.0 {
                let p = welded[v];
                point_dir[p] = add_line(point_dir[p], normalize(direction[v]), 1.0);
                point_log[p] = [point_log[p][0] + log_stretch[v][0], point_log[p][1] + log_stretch[v][1]];
                point_weight[p] += 1.0;
            }
        }
        for p in 0..point_count {
            if point_weight[p] > 0.0 {
                point_dir[p] = normalize(point_dir[p]);
                point_log[p] = [point_log[p][0] / point_weight[p], point_log[p][1] / point_weight[p]];
            }
        }
        for _ in 0..SMOOTHING_PASSES {
            let (mut next_dir, mut next_log) = (point_dir.clone(), point_log.clone());
            for p in 0..point_count {
                if point_weight[p] <= 0.0 {
                    continue;
                }
                let (mut dir, mut log, mut n) = (point_dir[p], point_log[p], 1.0);
                for &q in &neighbours[p] {
                    if point_weight[q] > 0.0 {
                        dir = add_line(dir, point_dir[q], 1.0);
                        log = [log[0] + point_log[q][0], log[1] + point_log[q][1]];
                        n += 1.0;
                    }
                }
                next_dir[p] = normalize(dir);
                next_log[p] = [log[0] / n, log[1] / n];
            }
            point_dir = next_dir;
            point_log = next_log;
        }

        (0..count)
            .map(|v| {
                let p = welded[v];
                if point_weight[p] <= 0.0 {
                    return PaintVertex { direction: [0.0; 3], stretch: [1.0, 1.0] };
                }
                // keep the direction in the vertex's own tangent plane after averaging across a crease
                let n = normalize(vertices[v].normal);
                let dir = normalize(sub(point_dir[p], scale(n, dot(point_dir[p], n))));
                PaintVertex {
                    direction: dir,
                    stretch: [point_log[p][0].exp(), point_log[p][1].exp()],
                }
            })
            .collect()
    }
}

// index of each vertex's welded point, and how many points there are
fn weld(vertices: &[Vertex]) -> (Vec<usize>, usize) {
    let mut points: HashMap<[i64; 3], usize> = HashMap::new();
    let welded = vertices
        .iter()
        .map(|v| {
            let key = v.position.map(|x| (x / WELD_STEP).round() as i64);
            let next = points.len();
            *points.entry(key).or_insert(next)
        })
        .collect();
    (welded, points.len())
}

fn neighbours(indices: &[u32], welded: &[usize], point_count: usize) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); point_count];
    for tri in indices.as_chunks::<3>().0 {
        let Some(points) = tri
            .iter()
            .map(|&i| welded.get(i as usize).copied())
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        for i in 0..3 {
            for j in 0..3 {
                if points[i] != points[j] && !out[points[i]].contains(&points[j]) {
                    out[points[i]].push(points[j]);
                }
            }
        }
    }
    out
}

// adds a line direction to a sum, flipped to agree with it: a direction and its opposite are the same stroke axis
fn add_line(sum: [f32; 3], dir: [f32; 3], w: f32) -> [f32; 3] {
    let sign = if dot(sum, dir) < 0.0 { -1.0 } else { 1.0 };
    [sum[0] + dir[0] * w * sign, sum[1] + dir[1] * w * sign, sum[2] + dir[2] * w * sign]
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}
fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = length(a);
    if l < 1.0e-12 { [0.0; 3] } else { scale(a, 1.0 / l) }
}
