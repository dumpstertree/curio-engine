use design_core::rng::Rng;

/// One straight piece of a crack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrackLine {
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// How far along the crack it is, from 0 to 1: the later, the older it is when it shows.
    pub at: f32,
}

impl CrackLine {
    /// A crack from `start` that sets out at `way` radians, `length` long, wandering, and forking by the chance `forks`.
    pub fn crack(rng: &mut Rng, start: [f32; 2], way: f32, length: f32, forks: f32) -> Vec<CrackLine> {
        const STEPS: usize = 14;
        let step = length / STEPS as f32;
        let mut out = vec![];
        let mut heads = vec![(start, way, 0usize)];
        let forked = rng.chance(forks).then(|| 3 + rng.pick(STEPS - 6));
        while let Some((mut p, way, first)) = heads.pop() {
            let mut lean = 0.0f32;
            for k in first..STEPS {
                // it goes a little way straight, then turns, and comes back to its way
                lean = (lean * 0.45 + rng.signed() * 0.75).clamp(-1.1, 1.1);
                let (s, c) = (way + lean).sin_cos();
                let to = [p[0] + c * step, p[1] + s * step];
                out.push(CrackLine { from: p, to, at: k as f32 / STEPS as f32 });
                p = to;
                if first == 0 && forked == Some(k) {
                    let side = if lean > 0.0 { -0.8 } else { 0.8 };
                    heads.push((p, way + side, k + 1 + (STEPS - k) / 3));
                }
            }
        }
        out
    }

    /// Whether it passes within `reach` of a point.
    pub fn is_near(&self, p: [f32; 2], reach: f32) -> bool {
        let d = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let l = (d[0] * d[0] + d[1] * d[1]).max(1e-12);
        let t = (((p[0] - self.from[0]) * d[0] + (p[1] - self.from[1]) * d[1]) / l).clamp(0.0, 1.0);
        let off = [p[0] - self.from[0] - d[0] * t, p[1] - self.from[1] - d[1] * t];
        off[0] * off[0] + off[1] * off[1] < reach * reach
    }
}
