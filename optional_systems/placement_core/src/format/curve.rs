/// Reshapes a value from 0 to 1 into another: points joined by straight lines. Empty leaves it as it is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Curve {
    pub points: Vec<[f32; 2]>,
}

impl Curve {
    pub fn new(points: &[[f32; 2]]) -> Curve {
        let mut curve = Curve { points: points.to_vec() };
        curve.tidy();
        curve
    }

    pub fn at(&self, t: f32) -> f32 {
        let Some(first) = self.points.first() else { return t };
        if t <= first[0] {
            return first[1];
        }
        for pair in self.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if t <= b[0] {
                let span = b[0] - a[0];
                return if span <= 0.0 { b[1] } else { a[1] + (b[1] - a[1]) * (t - a[0]) / span };
            }
        }
        self.points.last().map_or(t, |p| p[1])
    }

    /// Sorted by position, kept within 0 to 1 both ways, without points that are not numbers.
    pub fn tidy(&mut self) {
        self.points.retain(|p| p[0].is_finite() && p[1].is_finite());
        for p in &mut self.points {
            *p = p.map(|x| x.clamp(0.0, 1.0));
        }
        self.points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    }
}
