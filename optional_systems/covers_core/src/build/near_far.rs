use crate::{CoverFile, CoverOptions, Step};

// past this a blade would no longer look like the blade it was
const WIDEST: f32 = 3.0;
// share of the way from near to far over which nothing at all seems to be lost
const WHOLE: f32 = 0.25;

/// How a cover thins with distance: every element has its own distance to sink into the ground at, and those that stay
/// grow wider to make up for it.
#[derive(Debug, Clone, PartialEq)]
pub struct NearFar {
    /// From near to far.
    pub steps: Vec<Step>,
    /// Nothing is drawn from here on.
    pub far: f32,
}

impl NearFar {
    pub fn new(file: &CoverFile, options: &CoverOptions) -> NearFar {
        let near = file.number("near");
        let far = file.number("far").max(near + 0.1);
        let count = file.number("steps").max(1.0) as usize;
        // a pixel's height in metres, a metre away
        let view = if options.view.is_finite() { options.view.clamp(1.0, 170.0) } else { 60.0 };
        let pixel = 2.0 * (view.to_radians() * 0.5).tan() / options.lines.max(1) as f32;
        let steps = (0..=count)
            .map(|k| {
                let at = |k: f32| near + (far - near) * k / count as f32;
                let (from, middle, away) = match k {
                    0 => (0.0, near * 0.5, 0.0),
                    k => (at(k as f32 - 1.0), at(k as f32 - 0.5), (k as f32 - 0.5) / count as f32),
                };
                const RANKS: usize = 64;
                let left = (0..RANKS)
                    .map(|i| Step::left_at(away, (i as f32 + 0.5) / RANKS as f32))
                    .sum::<f32>()
                    / RANKS as f32;
                // how much ground it should still hide: evenly less from there on, so no step loses much at once
                let hides = 1.0 - ((away - WHOLE) / (1.0 - WHOLE)).max(0.0);
                Step {
                    from,
                    away,
                    wider: (hides / left.max(1e-3)).clamp(1.0, WIDEST),
                    thinnest: pixel * middle * file.number("min_pixels"),
                }
            })
            .collect();
        NearFar { steps, far }
    }

    /// The step that is drawn `distance` metres away; none past the last.
    pub fn at(&self, distance: f32) -> Option<usize> {
        if distance >= self.far {
            return None;
        }
        self.steps.iter().rposition(|x| distance >= x.from)
    }
}
