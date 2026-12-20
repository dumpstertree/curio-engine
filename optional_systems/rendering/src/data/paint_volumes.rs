use crate::data::mesh::Vertex;

/// A mesh's surface normal and palette UV (`uv0`) on a grid over its bounds, so the painterly shader can read one of each per stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintVolumes {
    /// Cells along each axis.
    pub resolution: usize,
    pub bounds_min: [f32; 3],
    pub bounds_size: [f32; 3],
    /// Unit normal per cell, x fastest, then y, then z.
    pub normals: Vec<[f32; 3]>,
    /// The palette UV of the surface nearest each cell's centre (never an average, so it is always a real palette colour).
    pub uvs: Vec<[f32; 2]>,
}

// the most samples along one triangle edge, so a huge triangle does not stall loading
const MAX_SAMPLES_PER_EDGE: usize = 16;

impl PaintVolumes {
    pub const RESOLUTION: usize = 32;

    pub fn bake(vertices: &[Vertex], indices: &[u32], resolution: usize) -> PaintVolumes {
        let resolution = resolution.max(1);
        let (bounds_min, bounds_size) = bounds(vertices);
        let cells = resolution * resolution * resolution;
        let mut normal_sum = vec![[0.0f32; 3]; cells];
        let mut nearest = vec![(f32::INFINITY, [0.0f32; 2]); cells];
        let mut volumes = PaintVolumes {
            resolution,
            bounds_min,
            bounds_size,
            normals: Vec::new(),
            uvs: Vec::new(),
        };
        let cell_size = (0..3)
            .map(|i| bounds_size[i] / resolution as f32)
            .fold(f32::INFINITY, f32::min);

        for tri in indices.as_chunks::<3>().0 {
            let Some([a, b, c]) = tri
                .iter()
                .map(|&i| vertices.get(i as usize))
                .collect::<Option<Vec<_>>>()
                .map(|v| [v[0], v[1], v[2]])
            else {
                continue;
            };
            let longest = [dist(a.position, b.position), dist(b.position, c.position), dist(c.position, a.position)]
                .into_iter()
                .fold(0.0, f32::max);
            let n = ((longest / (cell_size * 0.5)).ceil() as usize).clamp(1, MAX_SAMPLES_PER_EDGE);
            let area = length(cross(sub(b.position, a.position), sub(c.position, a.position))) * 0.5;
            let w = area / ((n + 1) * (n + 2) / 2) as f32;
            for i in 0..=n {
                for j in 0..=(n - i) {
                    let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                    let bary = [1.0 - u - v, u, v];
                    let pos = mix3(a.position, b.position, c.position, bary);
                    let normal = mix3(a.normal, b.normal, c.normal, bary);
                    let uv = [a.uv0[0] * bary[0] + b.uv0[0] * bary[1] + c.uv0[0] * bary[2], a.uv0[1] * bary[0] + b.uv0[1] * bary[1] + c.uv0[1] * bary[2]];
                    let cell = volumes.cell_of(pos);
                    let normal = normalize(normal);
                    normal_sum[cell] = [normal_sum[cell][0] + normal[0] * w, normal_sum[cell][1] + normal[1] * w, normal_sum[cell][2] + normal[2] * w];
                    let d = dist(pos, volumes.cell_centre(cell));
                    if d < nearest[cell].0 {
                        nearest[cell] = (d, uv);
                    }
                }
            }
        }

        let mut filled: Vec<bool> = (0..cells).map(|c| nearest[c].0.is_finite()).collect();
        let mut normals: Vec<[f32; 3]> = normal_sum.iter().map(|&n| normalize(n)).collect();
        let mut uvs: Vec<[f32; 2]> = nearest.iter().map(|&(_, uv)| uv).collect();
        for (c, n) in normals.iter_mut().enumerate() {
            // opposite faces in one thin cell cancel out; any facing still beats none
            if filled[c] && length(*n) == 0.0 {
                *n = [0.0, 1.0, 0.0];
            }
        }
        if !filled.iter().any(|&f| f) {
            normals.fill([0.0, 1.0, 0.0]);
            filled.fill(true);
        }
        // grow the surface cells outwards, so a stroke centre just off the surface still finds data
        while filled.iter().any(|&f| !f) {
            let mut next = filled.clone();
            for c in 0..cells {
                if filled[c] {
                    continue;
                }
                let mut sum = [0.0f32; 3];
                let mut uv = None;
                for q in volumes.face_neighbours(c) {
                    if filled[q] {
                        sum = [sum[0] + normals[q][0], sum[1] + normals[q][1], sum[2] + normals[q][2]];
                        uv.get_or_insert(uvs[q]);
                    }
                }
                if let Some(uv) = uv {
                    normals[c] = if length(sum) > 0.0 { normalize(sum) } else { [0.0, 1.0, 0.0] };
                    uvs[c] = uv;
                    next[c] = true;
                }
            }
            filled = next;
        }

        volumes.normals = normals;
        volumes.uvs = uvs;
        volumes
    }

    /// The cell holding an object-space position, clamped into the grid.
    pub fn cell_of(&self, position: [f32; 3]) -> usize {
        let r = self.resolution;
        let i = |axis: usize| (((position[axis] - self.bounds_min[axis]) / self.bounds_size[axis] * r as f32).floor() as isize).clamp(0, r as isize - 1) as usize;
        i(0) + r * (i(1) + r * i(2))
    }
    pub fn normal_at(&self, position: [f32; 3]) -> [f32; 3] {
        self.normals[self.cell_of(position)]
    }
    pub fn uv_at(&self, position: [f32; 3]) -> [f32; 2] {
        self.uvs[self.cell_of(position)]
    }

    fn cell_centre(&self, cell: usize) -> [f32; 3] {
        let r = self.resolution;
        let index = [cell % r, (cell / r) % r, cell / (r * r)];
        [0, 1, 2].map(|a| self.bounds_min[a] + (index[a] as f32 + 0.5) / r as f32 * self.bounds_size[a])
    }
    fn face_neighbours(&self, cell: usize) -> impl Iterator<Item = usize> {
        let r = self.resolution as isize;
        let (x, y, z) = (cell as isize % r, (cell as isize / r) % r, cell as isize / (r * r));
        [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)]
            .into_iter()
            .map(move |(dx, dy, dz)| (x + dx, y + dy, z + dz))
            .filter(move |&(x, y, z)| x >= 0 && y >= 0 && z >= 0 && x < r && y < r && z < r)
            .map(move |(x, y, z)| (x + r * (y + r * z)) as usize)
    }
}

// the vertices' box, half a cell larger on every side and never flat, so a plane still gets a grid
fn bounds(vertices: &[Vertex]) -> ([f32; 3], [f32; 3]) {
    let Some(first) = vertices.first() else {
        return ([-0.5; 3], [1.0; 3]);
    };
    let (mut min, mut max) = (first.position, first.position);
    for v in vertices {
        for a in 0..3 {
            min[a] = min[a].min(v.position[a]);
            max[a] = max[a].max(v.position[a]);
        }
    }
    let largest = (0..3)
        .map(|a| max[a] - min[a])
        .fold(0.0, f32::max)
        .max(1.0e-3);
    let pad = largest / PaintVolumes::RESOLUTION as f32 * 0.5;
    let size = [0, 1, 2].map(|a| (max[a] - min[a]).max(largest * 0.05) + pad * 2.0);
    let min = [0, 1, 2].map(|a| (min[a] + max[a]) * 0.5 - size[a] * 0.5);
    (min, size)
}

fn mix3(a: [f32; 3], b: [f32; 3], c: [f32; 3], w: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] * w[0] + b[i] * w[1] + c[i] * w[2])
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn length(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    length(sub(a, b))
}
fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = length(a);
    if l < 1.0e-12 { [0.0; 3] } else { [a[0] / l, a[1] / l, a[2] / l] }
}
