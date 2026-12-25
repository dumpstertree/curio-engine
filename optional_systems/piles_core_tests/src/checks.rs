//! What the tests measure on a built pile, from its mesh alone and not from what the builder says of itself.
use piles_core::{Built, NOT_A_PIECE, PileFile, Surroundings};

pub type Triangle = [[f32; 3]; 3];

pub fn pile(text: &str) -> PileFile {
    let (pile, fixes) = PileFile::read(text);
    assert!(fixes.is_empty(), "{fixes:?}");
    pile
}

/// The triangles of each placed piece at full detail; the mound's last.
pub fn triangles(built: &Built) -> Vec<Vec<Triangle>> {
    let mut out = vec![vec![]; built.placed.len() + 1];
    let mesh = &built.levels[0].mesh;
    for t in mesh.indices.chunks(3) {
        let v = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
        let piece = if v[0].piece == NOT_A_PIECE { built.placed.len() } else { v[0].piece as usize };
        out[piece].push(v.map(|x| x.position));
    }
    out
}

fn heights_at(piece: &[Triangle], x: f32, z: f32) -> Option<[f32; 2]> {
    let mut out: Option<[f32; 2]> = None;
    for [a, b, c] in piece {
        let area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
        if area.abs() < 1e-14 {
            continue;
        }
        let v = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / area;
        let w = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / area;
        if v < -1e-3 || w < -1e-3 || v + w > 1.002 {
            continue;
        }
        let y = a[1] + (b[1] - a[1]) * v + (c[1] - a[1]) * w;
        out = Some(out.map_or([y, y], |[lo, hi]| [lo.min(y), hi.max(y)]));
    }
    out
}

fn extent(piece: &[Triangle]) -> [[f32; 2]; 3] {
    [0, 1, 2].map(|i| {
        piece
            .iter()
            .flatten()
            .fold([f32::MAX, f32::MIN], |[lo, hi], p| [lo.min(p[i]), hi.max(p[i])])
    })
}

/// The placed pieces that touch neither the ground nor another piece nor the mound.
pub fn floating(built: &Built, around: &Surroundings) -> Vec<usize> {
    let all = triangles(built);
    let boxes: Vec<_> = all.iter().map(|x| extent(x)).collect();
    let near = 1e-3;
    (0..built.placed.len())
        .filter(|&i| {
            let piece = &all[i];
            // under the ground altogether
            if piece.is_empty()
                || piece
                    .iter()
                    .flatten()
                    .any(|p| p[1] <= around.ground_at(p[0], p[2]) + near)
            {
                return false;
            }
            !(0..all.len())
                .filter(|&j| j != i && !all[j].is_empty())
                .any(|j| {
                    let (a, b) = (boxes[i], boxes[j]);
                    let over = [0, 1, 2].map(|k| [a[k][0].max(b[k][0]), a[k][1].min(b[k][1])]);
                    if over.iter().any(|x| x[0] > x[1] + near) {
                        return false;
                    }
                    // the solids overlap, or meet, somewhere over the ground both cover
                    const N: usize = 60;
                    (0..=N * N + 2 * N).any(|n| {
                        let at = |k: usize, m: usize| over[k][0] + (over[k][1] - over[k][0]) * m as f32 / N as f32;
                        let (x, z) = (at(0, n % (N + 1)), at(2, n / (N + 1)));
                        match (heights_at(piece, x, z), heights_at(&all[j], x, z)) {
                            (Some(a), Some(b)) => a[0] <= b[1] + near && b[0] <= a[1] + near,
                            _ => false,
                        }
                    })
                })
        })
        .collect()
}
