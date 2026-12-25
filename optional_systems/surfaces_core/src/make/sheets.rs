//! Making the pictures and the meshes that show them: every part has a place in a picture, a texel wider than it is to each
//! side so nothing of its neighbour there shows, and a part too large for one is cut between two texels.
use crate::make::chart::Chart;
use crate::make::mesher::Mesher;
use crate::make::patch::Patch;
use crate::make::shown::Shown;
use crate::make::surface::Surface;
use crate::make::texel::Texel;
use crate::make::worker::Worker;
use crate::{Floor, Follows, Look, Made, Parts, Picture, Sheet};
use design_core::share::each_with;

// texels round a patch, made as the rest
pub const ROUND: i32 = 1;
// the most texels of a patch's side
const PATCH: i32 = 1024;
// texels made at a time, along and down
const BLOCK: [i32; 2] = [64, 32];
// what shows less than this is not drawn over a mesh
const SHOWS: f32 = 0.07;

pub fn make(surface: &Surface, parts: &Parts, look: Look) -> Made {
    let k = surface.texel;
    let most = PATCH.min(surface.largest as i32 - ROUND * 2);
    let mut patches: Vec<(Patch, Option<Floor>)> = vec![];
    let mut cut = |chart: usize, lo: [f32; 2], hi: [f32; 2], floor: Option<Floor>| {
        // a side a hair past a texel does not take the next
        let from = lo.map(|x| (x / k + 1e-3).floor() as i32);
        let to = [0, 1].map(|i| ((hi[i] / k - 1e-3).ceil() as i32).max(from[i] + 1));
        let mut v = from[1];
        while v < to[1] {
            let next = to[1].min(v + most);
            let mut u = from[0];
            while u < to[0] {
                let past = to[0].min(u + most);
                patches.push((Patch { chart, from: [u, v], to: [past, next] }, floor));
                u = past;
            }
            v = next;
        }
    };
    for floor in parts
        .floors
        .iter()
        .filter_map(|i| surface.place.floors.get(*i))
        .filter(|x| x.is_sound())
    {
        cut(0, floor.min, floor.max, Some(*floor));
    }
    let faces = parts.faces.iter().map(|i| i + 1);
    let columns = parts
        .columns
        .iter()
        .map(|i| i + 1 + surface.place.faces.len());
    for chart in faces
        .chain(columns)
        .filter(|i| surface.sound.get(*i) == Some(&true))
    {
        if let Some((lo, hi)) = surface.charts[chart].bounds() {
            cut(chart, lo, hi, None);
        }
    }

    // in small blocks, whose texels have most of what they are worked out from in common
    let mut blocks = vec![];
    for (i, (patch, _)) in patches.iter().enumerate() {
        let (from, to) = (patch.from.map(|x| x - ROUND), patch.to.map(|x| x + ROUND));
        for v in (from[1]..to[1]).step_by(BLOCK[1] as usize) {
            for u in (from[0]..to[0]).step_by(BLOCK[0] as usize) {
                blocks.push((i, [u, v], [(u + BLOCK[0]).min(to[0]), (v + BLOCK[1]).min(to[1])]));
            }
        }
    }
    let made = each_with(
        &blocks,
        || Worker::new(surface),
        |worker, (i, from, to)| {
            let chart = patches[*i].0.chart;
            let mut out = Vec::with_capacity(((to[1] - from[1]) * (to[0] - from[0]) * 4) as usize);
            for v in from[1]..to[1] {
                for u in from[0]..to[0] {
                    let texel = worker.texel(chart, [u, v], false);
                    let [r, g, b] = paint(surface, worker, &texel, look, chart, [u, v]);
                    let shown = !surface.over || texel.shown > SHOWS || look != Look::Real;
                    out.extend([r, g, b, if shown { 255 } else { 0 }]);
                }
            }
            out
        },
    );
    let mut texels: Vec<Vec<u8>> = patches
        .iter()
        .map(|x| x.0.size().map(|x| x as usize + ROUND as usize * 2))
        .map(|[w, h]| vec![0; w * h * 4])
        .collect();
    for ((i, from, to), rows) in blocks.iter().zip(made) {
        let patch = &patches[*i].0;
        let wide = (patch.size()[0] as usize + ROUND as usize * 2) * 4;
        let long = (to[0] - from[0]) as usize * 4;
        let first = (from[1] - patch.from[1] + ROUND) as usize * wide + (from[0] - patch.from[0] + ROUND) as usize * 4;
        for (n, row) in rows.chunks_exact(long).enumerate() {
            let at = first + n * wide;
            texels[*i][at..at + long].copy_from_slice(row);
        }
    }

    // nothing is drawn, and takes no room, where nothing shows
    let kept: Vec<usize> = (0..patches.len())
        .filter(|i| texels[*i].chunks_exact(4).any(|x| x[3] > 0))
        .collect();
    let sizes: Vec<[u32; 2]> = kept
        .iter()
        .map(|i| patches[*i].0.size().map(|x| x + ROUND as u32 * 2))
        .collect();
    let (places, pictures) = pack(&sizes, surface.largest);
    let mut made = Made {
        sheets: pictures
            .iter()
            .map(|[w, h]| Sheet { picture: Picture::new(*w, *h), ..Default::default() })
            .collect(),
    };
    for ((i, size), (sheet, at)) in kept.iter().zip(&sizes).zip(&places) {
        let sheet = &mut made.sheets[*sheet];
        let wide = sheet.picture.width as usize * 4;
        for (y, row) in texels[*i].chunks_exact(size[0] as usize * 4).enumerate() {
            let start = (at[1] as usize + y) * wide + at[0] as usize * 4;
            sheet.picture.rgba[start..start + row.len()].copy_from_slice(row);
        }
        let (patch, floor) = &patches[*i];
        let shown = Shown { size: *size, texels: &texels[*i] };
        let mut mesh = Mesher { surface, sheet, patch, at: *at, shown };
        match (&surface.charts[patch.chart], floor) {
            (Chart::Floor, Some(floor)) => mesh.floor(floor),
            (Chart::Wall { .. }, _) => mesh.wall(),
            (Chart::Column { .. }, _) => mesh.column(),
            _ => {}
        }
    }
    made
}

fn paint(surface: &Surface, worker: &Worker, texel: &Texel, look: Look, chart: usize, at: [i32; 2]) -> [u8; 3] {
    let grey = |x: f32| [(x.clamp(0.0, 1.0) * 255.0).round() as u8; 3];
    let lit = |on: bool| if on { texel.colour.shade(1.25) } else { texel.colour.shade(0.3) }.bytes();
    let piece = worker.piece.as_ref();
    match look {
        Look::Real => texel.colour.bytes(),
        Look::Pieces => match piece {
            Some((x, kept)) if x.edge > 0.0 && !texel.gone => grey(0.3 + 0.7 * (kept.key % 97) as f32 / 96.0),
            Some(_) => grey(if texel.gone { 0.0 } else { 0.15 }),
            None => grey(0.0),
        },
        Look::Broken => grey(texel.broken),
        Look::Height => grey(texel.height / 0.1 + 0.7),
        Look::Layer(i) => grey(
            surface
                .layers
                .iter()
                .position(|x| x.index == i)
                .map_or(0.0, |n| worker.amounts[n]),
        ),
        Look::Follows(follows) => lit(match (follows, piece) {
            (Follows::None, _) | (_, None) => true,
            (Follows::Piece, Some((x, kept))) => x.edge > 0.0 && kept.gone == 0,
            (Follows::Joints, Some((x, _))) => x.edge <= 0.0,
            (Follows::Edges, Some((x, kept))) => x.edge > 0.0 && x.edge < 0.12 && kept.gone == 0,
        }),
        Look::Piece(key) => {
            let round = piece.is_some_and(|x| x.1.key == key && x.0.edge > 0.0 && x.0.edge < surface.texel * 1.6);
            if round { [255, 224, 96] } else { texel.colour.bytes() }
        }
        Look::Map => {
            let (name, source) = &surface.shown_map;
            grey(match (source, name.as_str()) {
                (Some(source), _) => worker.read_at(source, chart, at),
                (None, "paved") => (piece.is_some() && !texel.gone) as u8 as f32,
                (None, "broken") => texel.broken,
                (None, name) => surface
                    .layers
                    .iter()
                    .zip(&worker.amounts)
                    .filter(|x| x.0.leaves == name)
                    .map(|x| *x.1)
                    .fold(0.0, f32::max),
            })
        }
    }
}

// a place for each size on pictures at most `most` a side, and how large the pictures come to be
fn pack(sizes: &[[u32; 2]], most: u32) -> (Vec<(usize, [u32; 2])>, Vec<[u32; 2]>) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse((sizes[*i][1], sizes[*i][0])));
    // no wider than makes a square of them all
    let area: u64 = sizes.iter().map(|x| x[0] as u64 * x[1] as u64).sum();
    let widest = sizes.iter().map(|x| x[0]).max().unwrap_or(1);
    let wide = (((area as f64).sqrt() * 1.05).ceil() as u32).clamp(widest, most.max(widest));
    let mut places = vec![(0, [0; 2]); sizes.len()];
    let mut pictures: Vec<[u32; 2]> = vec![];
    // how high each picture is filled: where each step starts, and its height
    let mut tops: Vec<Vec<(u32, u32)>> = vec![];
    for i in order {
        let [w, h] = sizes[i];
        // as low as it can lie, and then as far to the left
        let lowest = |top: &[(u32, u32)]| {
            (0..top.len())
                .filter(|k| top[*k].0 + w <= wide)
                .map(|k| {
                    (
                        top[k..]
                            .iter()
                            .take_while(|x| x.0 < top[k].0 + w)
                            .map(|x| x.1)
                            .max()
                            .unwrap_or(0),
                        top[k].0,
                    )
                })
                .min()
        };
        let found = tops
            .iter()
            .enumerate()
            .filter_map(|(n, top)| Some((n, lowest(top)?)))
            .find(|(_, (y, _))| y + h <= most);
        let (on, (y, x)) = found.unwrap_or_else(|| {
            tops.push(vec![(0, 0)]);
            pictures.push([0, 0]);
            (tops.len() - 1, (0, 0))
        });
        places[i] = (on, [x, y]);
        pictures[on] = [pictures[on][0].max(x + w), pictures[on][1].max(y + h)];
        let top = &mut tops[on];
        // what goes on past its right side stays as high as it was
        let after = top.iter().rev().find(|t| t.0 <= x + w).map_or(0, |t| t.1);
        let mut new: Vec<(u32, u32)> = top.iter().copied().filter(|t| t.0 < x).collect();
        new.push((x, y + h));
        if x + w < wide {
            new.push((x + w, after));
        }
        new.extend(top.iter().copied().filter(|t| t.0 > x + w));
        *top = new;
    }
    (places, pictures)
}
