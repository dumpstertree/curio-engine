//! What the tests measure on a cover, from its meshes alone and not from what the builder says of itself.
use covers_core::{Cover, CoverFile, CoverMesh, CoverOptions, Ground, STARTING_POINTS};
use std::collections::BTreeMap;

pub fn file(text: &str) -> CoverFile {
    let (file, fixes) = CoverFile::read(text);
    assert!(fixes.is_empty(), "{fixes:?}");
    file
}

pub fn starter(name: &str) -> CoverFile {
    file(STARTING_POINTS.iter().find(|x| x.0 == name).unwrap().1)
}

pub fn cover(text: &str, ground: &Ground) -> Cover {
    let cover = Cover::new(&file(text), ground, &CoverOptions::default());
    assert!(cover.fixes.is_empty(), "{:?}", cover.fixes);
    cover
}

/// One element of a mesh, put back together from its corners.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub layer: usize,
    /// Its root in the world.
    pub root: [f32; 3],
    /// How far its highest corner is over its root.
    pub height: f32,
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// Half the area of all its triangles: both sides of a sheet are drawn.
    pub area: f32,
    /// Its colour, by area, in linear light.
    pub colour: [f32; 3],
}

pub fn to_linear(x: f32) -> f32 {
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

/// The elements of a mesh whose positions are measured from `origin`.
pub fn seen(cover: &Cover, mesh: &CoverMesh, origin: [f32; 3]) -> Vec<Seen> {
    let mut out: BTreeMap<([u32; 3], u32, u32), Seen> = BTreeMap::new();
    for t in mesh.indices.chunks(3) {
        let v = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
        let key = (v[0].root.map(f32::to_bits), v[0].sway[2].to_bits(), v[0].sway[3] as u32);
        let root = [0, 1, 2].map(|i| v[0].root[i] + origin[i]);
        let e = out.entry(key).or_insert(Seen {
            layer: v[0].sway[3] as usize,
            root,
            height: 0.0,
            low: [f32::MAX; 3],
            high: [f32::MIN; 3],
            area: 0.0,
            colour: [0.0; 3],
        });
        let p = v.map(|v| [0, 1, 2].map(|i| v.position[i] + origin[i]));
        for q in p {
            for i in 0..3 {
                e.low[i] = e.low[i].min(q[i]);
                e.high[i] = e.high[i].max(q[i]);
            }
        }
        e.height = e.high[1] - root[1];
        let (a, b) = ([0, 1, 2].map(|i| p[1][i] - p[0][i]), [0, 1, 2].map(|i| p[2][i] - p[0][i]));
        let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let area = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() * 0.25;
        // points spread over the triangle, leaving out what is cut away
        const N: usize = 6;
        for i in 0..N {
            for j in 0..N - i {
                let w = [(i as f32 + 1.0 / 3.0) / N as f32, (j as f32 + 1.0 / 3.0) / N as f32];
                let w = [w[0], w[1], 1.0 - w[0] - w[1]];
                let c = cover
                    .picture()
                    .sample([0, 1].map(|k| (0..3).map(|n| v[n].uv[k] * w[n]).sum()));
                if c[3] >= 128 {
                    let part = area / (N * (N + 1) / 2) as f32;
                    e.area += part;
                    (0..3).for_each(|k| e.colour[k] += to_linear(c[k] as f32 / 255.0) * part);
                }
            }
        }
    }
    out.into_values()
        .map(|mut e| {
            e.colour = e.colour.map(|x| x / e.area.max(1e-12));
            e
        })
        .collect()
}
