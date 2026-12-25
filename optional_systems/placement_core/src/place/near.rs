//! The `near` map: 1 at a shape, fading with distance, straight or round what blocks it.
use crate::Space;
use crate::maths::length;
use crate::place::barriers::Barriers;
use crate::place::near_options::NearOptions;
use crate::place::reach::Reach;
use crate::space::shape::{nearest_on_area, nearest_on_line, nearest_on_point};
use std::collections::BinaryHeap;

enum Source<'a> {
    Point([f32; 3]),
    Line(&'a [[f32; 2]]),
    Area(&'a [[f32; 2]]),
}

impl Source<'_> {
    fn nearest(&self, at: [f32; 2]) -> ([f32; 2], f32) {
        match self {
            Source::Point(p) => nearest_on_point(*p, at),
            Source::Line(x) => nearest_on_line(x, at),
            Source::Area(x) => nearest_on_area(x, at),
        }
    }

    // the squares, across and along, within `range` of it: from the first up to but not including the last
    fn reach(&self, space: &Space, range: f32) -> [[usize; 2]; 2] {
        let (corners, wide): (&[[f32; 2]], f32) = match self {
            Source::Point([x, z, radius]) => (&[[*x, *z]], *radius),
            Source::Line(x) | Source::Area(x) => (x, 0.0),
        };
        [(0, space.width), (1, space.depth)].map(|(k, count)| {
            let ends = corners
                .iter()
                .fold([f32::MAX, f32::MIN], |[lo, hi], p| [lo.min(p[k]), hi.max(p[k])]);
            // a square more each way than rounding could need
            let square = |x: f32| ((x - space.origin[k]) / space.square).floor();
            [(square(ends[0] - wide - range) - 1.0).max(0.0) as usize, ((square(ends[1] + wide + range) + 2.0).max(0.0) as usize).min(count)]
        })
    }

    // places on it to look at when the nearest one is hidden
    fn samples(&self, step: f32) -> Vec<[f32; 2]> {
        let corners = match self {
            Source::Point(_) => return vec![],
            Source::Line(x) => x.to_vec(),
            Source::Area(x) => x.iter().chain(x.first()).copied().collect(),
        };
        let mut out = vec![];
        for w in corners.windows(2) {
            let n = (length(w[1][0] - w[0][0], w[1][1] - w[0][1]) / step)
                .ceil()
                .clamp(1.0, 2000.0) as usize;
            out.extend((0..=n).map(|i| [0, 1].map(|k| w[0][k] + (w[1][k] - w[0][k]) * i as f32 / n as f32)));
        }
        out
    }
}

/// A value for each square of `space`.
pub fn near(space: &Space, options: &NearOptions) -> Vec<f32> {
    let mut sources: Vec<Source> = vec![];
    for shape in &options.shapes {
        sources.extend(shape.points.iter().map(|x| Source::Point(*x)));
        sources.extend(shape.lines.iter().map(|x| Source::Line(x)));
        sources.extend(shape.areas.iter().map(|x| Source::Area(x)));
    }
    let barriers = Barriers::new(&options.blocked_by);
    let mut distance = vec![f32::INFINITY; space.squares()];
    let mut out = vec![0.0f32; space.squares()];
    let value = |d: f32| (1.0 - d / options.range).max(0.0);
    for source in &sources {
        if (options.stopped)() {
            return out;
        }
        let samples = if barriers.is_empty() { vec![] } else { source.samples(space.square) };
        let [across, along] = source.reach(space, options.range);
        for v in along[0]..along[1] {
            if (options.stopped)() {
                return out;
            }
            for i in v * space.width + across[0]..v * space.width + across[1].max(across[0]) {
                if let Some(d) = seen(source, space.centre(i), options.range, &barriers, &samples) {
                    distance[i] = distance[i].min(d);
                }
            }
        }
        if options.add {
            if options.around {
                spread(space, &mut distance, options.range, &barriers);
            }
            for (out, distance) in out.iter_mut().zip(&mut distance) {
                *out = (*out + value(*distance)).min(1.0);
                *distance = f32::INFINITY;
            }
        }
    }
    if !options.add {
        if options.around {
            spread(space, &mut distance, options.range, &barriers);
        }
        out = distance.into_iter().map(value).collect();
    }
    out
}

/// How far the nearest place of `source` is that nothing hides from `at`.
fn seen(source: &Source, at: [f32; 2], range: f32, barriers: &Barriers, samples: &[[f32; 2]]) -> Option<f32> {
    let (place, distance) = source.nearest(at);
    if distance >= range {
        return None;
    }
    if barriers.is_empty() || !barriers.between(at, place) {
        return Some(distance);
    }
    let mut others: Vec<(f32, [f32; 2])> = samples
        .iter()
        .map(|p| (length(p[0] - at[0], p[1] - at[1]), *p))
        .filter(|x| x.0 < range)
        .collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    others
        .into_iter()
        .find(|x| !barriers.between(at, x.1))
        .map(|x| x.0)
}

/// Carries distances from square to square into what is hidden, never through a barrier.
fn spread(space: &Space, distance: &mut [f32], range: f32, barriers: &Barriers) {
    if barriers.is_empty() {
        return;
    }
    let mut heap: BinaryHeap<Reach> = distance
        .iter()
        .enumerate()
        .filter(|x| x.1.is_finite())
        .map(|(square, d)| Reach { distance: *d, square })
        .collect();
    while let Some(Reach { distance: d, square }) = heap.pop() {
        if d > distance[square] {
            continue;
        }
        let (u, v) = ((square % space.width) as i64, (square / space.width) as i64);
        for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (x, y) = (u + du, v + dv);
            if x < 0 || y < 0 || x >= space.width as i64 || y >= space.depth as i64 {
                continue;
            }
            let next = y as usize * space.width + x as usize;
            let further = d + if du != 0 && dv != 0 { std::f32::consts::SQRT_2 } else { 1.0 } * space.square;
            if further < distance[next].min(range) && !barriers.between(space.centre(square), space.centre(next)) {
                distance[next] = further;
                heap.push(Reach { distance: further, square: next });
            }
        }
    }
}
