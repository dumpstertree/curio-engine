use crate::make::chart::Chart;
use crate::make::patch::Patch;
use crate::make::sheets::ROUND;
use crate::make::shown::Shown;
use crate::make::surface::Surface;
use crate::{Floor, Sheet, SheetVertex, Skin};
use design_core::maths::{V3, norm};

// a triangle seen this nearly edge on would only smear a line of the picture
const EDGE_ON: f32 = 0.15;

/// Makes the mesh that shows one patch.
pub struct Mesher<'a> {
    pub surface: &'a Surface,
    pub sheet: &'a mut Sheet,
    pub patch: &'a Patch,
    /// Where its texels are in the picture.
    pub at: [u32; 2],
    pub shown: Shown<'a>,
}

// from `lo` to `hi`, cut at every whole `step`
fn cuts(lo: f32, hi: f32, step: Option<f32>) -> Vec<f32> {
    let mut out = vec![lo];
    if let Some(step) = step {
        let mut k = (lo / step).floor() + 1.0;
        while k * step < hi - 1e-3 {
            if k * step > lo + 1e-3 {
                out.push(k * step);
            }
            k += 1.0;
        }
    }
    out.push(hi);
    out
}

impl Mesher<'_> {
    // in texels of the patch and those round it
    fn texel(&self, sheet: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|i| sheet[i] / self.surface.texel - self.patch.from[i] as f32 + ROUND as f32)
    }

    fn vertex(&mut self, position: V3, normal: V3, sheet: [f32; 2]) -> u32 {
        let at = self.texel(sheet);
        let picture = &self.sheet.picture;
        let uv = [(at[0] + self.at[0] as f32) / picture.width as f32, (at[1] + self.at[1] as f32) / picture.height as f32];
        self.sheet
            .vertices
            .push(SheetVertex { position, normal, uv });
        self.sheet.vertices.len() as u32 - 1
    }

    // whether any of what is between points of the sheet shows
    fn is_shown(&self, points: &[[f32; 2]]) -> bool {
        if !self.surface.over {
            return true;
        }
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in points.iter().map(|x| self.texel(*x)) {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        self.shown.any(lo, hi)
    }

    // corners counter-clockwise from the front, each with where it is on the sheet
    fn quad(&mut self, corners: [(V3, V3, [f32; 2]); 4]) {
        if !self.is_shown(&corners.map(|x| x.2)) {
            return;
        }
        let [a, b, c, d] = corners.map(|(p, n, at)| self.vertex(p, n, at));
        self.sheet.indices.extend([a, b, c, a, c, d]);
    }

    // the patch's own part of a sheet from `lo` to `hi`
    fn within(&self, lo: [f32; 2], hi: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let k = self.surface.texel;
        ([0, 1].map(|i| lo[i].max(self.patch.from[i] as f32 * k)), [0, 1].map(|i| hi[i].min(self.patch.to[i] as f32 * k)))
    }

    pub fn floor(&mut self, floor: &Floor) {
        let (lo, hi) = self.within(floor.min, floor.max);
        let surface = self.surface;
        let space = surface
            .space
            .as_ref()
            .filter(|x| floor.rolls && x.height.is_some());
        let step = match space {
            Some(x) => Some(x.square),
            None => surface.over.then_some(1.0),
        };
        let vertex = |x: f32, z: f32| {
            let (y, normal) = match space {
                Some(space) => {
                    let e = space.square * 0.5;
                    let rise = |dx: f32, dz: f32| (space.height_at([x + dx, z + dz]) - space.height_at([x - dx, z - dz])) / (e * 2.0);
                    (space.height_at([x, z]), norm([-rise(e, 0.0), 1.0, -rise(0.0, e)]))
                }
                None => (0.0, [0.0, 1.0, 0.0]),
            };
            ([x, floor.y + y + surface.lift, z], normal, [x, z])
        };
        let (xs, zs) = (cuts(lo[0], hi[0], step), cuts(lo[1], hi[1], step));
        for z in zs.windows(2) {
            for x in xs.windows(2) {
                self.quad([vertex(x[0], z[0]), vertex(x[0], z[1]), vertex(x[1], z[1]), vertex(x[1], z[0])]);
            }
        }
    }

    pub fn wall(&mut self) {
        let surface = self.surface;
        let chart = &surface.charts[self.patch.chart];
        let (Chart::Wall { face, out, start, rate, .. }, Some((lo, hi))) = (chart, chart.bounds()) else { return };
        let (lo, hi) = self.within(lo, hi);
        // in metres along and up
        let (a, b) = ((lo[0] - start) * rate, (hi[0] - start) * rate);
        let along = [a.min(b).max(0.0), a.max(b).min(face.width)];
        let up = [(-hi[1] - face.foot[1]).max(0.0), (-lo[1] - face.foot[1]).min(face.height)];
        if let Some(skin) = &face.skin {
            for triangle in skin
                .triangles
                .iter()
                .filter(|t| t.iter().flatten().all(|x| x.is_finite()))
            {
                let n = Skin::normal(triangle);
                if n[2] < if surface.over { EDGE_ON } else { -0.01 } {
                    continue;
                }
                let part = clip(clip(triangle.to_vec(), 0, along), 1, up);
                let on: Vec<[f32; 2]> = part.iter().map(|p| chart.sheet([p[0], p[1]])).collect();
                if part.len() < 3 || !self.is_shown(&on) {
                    continue;
                }
                let normal = [face.along[0] * n[0] + out[0] * n[2], n[1], face.along[1] * n[0] + out[1] * n[2]];
                let ids: Vec<u32> = part
                    .iter()
                    .zip(on)
                    .map(|(p, at)| self.vertex(face.place(p[0], p[1], p[2] + surface.lift), normal, at))
                    .collect();
                for k in 1..ids.len() - 1 {
                    self.sheet.indices.extend([ids[0], ids[k], ids[k + 1]]);
                }
            }
            return;
        }
        let normal = [out[0], 0.0, out[1]];
        let vertex = |s: f32, y: f32| (face.place(s, y, surface.lift), normal, chart.sheet([s, y]));
        let step = surface.over.then_some(1.0);
        for y in cuts(up[0], up[1], step).windows(2) {
            for s in cuts(along[0], along[1], step).windows(2) {
                self.quad([vertex(s[0], y[1]), vertex(s[0], y[0]), vertex(s[1], y[0]), vertex(s[1], y[1])]);
            }
        }
    }

    pub fn column(&mut self) {
        let surface = self.surface;
        let chart = &surface.charts[self.patch.chart];
        let (Chart::Column { column, corners, .. }, Some((lo, hi))) = (chart, chart.bounds()) else { return };
        let (lo, hi) = self.within(lo, hi);
        let up = [-hi[1] - column.foot[1], -lo[1] - column.foot[1]];
        let sides = column.outline.len();
        let out_of = |i: usize| {
            let i = i % sides;
            let (a, b) = (column.outline[i], column.outline[(i + 1) % sides]);
            let l = (corners[i + 1] - corners[i]).max(1e-6);
            [-(b[1] - a[1]) / l, (b[0] - a[0]) / l]
        };
        // rounded where two sides are nearly in line
        let blend = |own: [f32; 2], next: [f32; 2]| if own[0] * next[0] + own[1] * next[1] > 0.8 { [own[0] + next[0], own[1] + next[1]] } else { own };
        for band in &column.bands {
            let (y0, y1) = (band.y[0].max(up[0]), band.y[1].min(up[1]));
            if y1 - y0 < 1e-4 {
                continue;
            }
            let lean = (band.scale[0] - band.scale[1]) / (band.y[1] - band.y[0]);
            for i in 0..sides {
                let (u0, u1) = (corners[i].max(lo[0]), corners[i + 1].min(hi[0]));
                if u1 - u0 < 1e-4 {
                    continue;
                }
                let (a, b) = (column.outline[i], column.outline[(i + 1) % sides]);
                let ends = [blend(out_of(i), out_of(i + sides - 1)), blend(out_of(i), out_of(i + 1))];
                let vertex = |u: f32, y: f32| {
                    let t = (u - corners[i]) / (corners[i + 1] - corners[i]).max(1e-6);
                    let scale = band.scale[0] + (band.scale[1] - band.scale[0]) * (y - band.y[0]) / (band.y[1] - band.y[0]);
                    let p = [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
                    let n = [0, 1].map(|k| ends[0][k] + (ends[1][k] - ends[0][k]) * t);
                    let normal = norm([n[0], lean * p[0].hypot(p[1]) * n[0].hypot(n[1]), n[1]]);
                    let at = [0, 1].map(|k| column.foot[k * 2] + p[k] * scale + n[k] / n[0].hypot(n[1]).max(1e-6) * surface.lift);
                    ([at[0], column.foot[1] + y, at[1]], normal, chart.sheet([u, y]))
                };
                for y in cuts(y0, y1, Some(1.0)).windows(2) {
                    self.quad([vertex(u0, y[1]), vertex(u0, y[0]), vertex(u1, y[0]), vertex(u1, y[1])]);
                }
            }
        }
    }
}

// the part of a polygon between two values along `axis`
fn clip(corners: Vec<V3>, axis: usize, [lo, hi]: [f32; 2]) -> Vec<V3> {
    let half = |corners: Vec<V3>, at: f32, sign: f32| {
        let mut out = vec![];
        for (i, a) in corners.iter().enumerate() {
            let b = &corners[(i + 1) % corners.len()];
            let (da, db) = ((a[axis] - at) * sign, (b[axis] - at) * sign);
            if da >= 0.0 {
                out.push(*a);
            }
            if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                let t = da / (da - db);
                out.push([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t));
            }
        }
        out
    };
    half(half(corners, lo, 1.0), hi, -1.0)
}
