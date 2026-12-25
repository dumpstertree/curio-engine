//! The pictures a card can be made with: shapes, not subjects.

/// How far along the shape `kind` the point `x` (-1 to 1 across), `y` (0 at its foot to 1) is, from 0 at its root to 1
/// at its tip; none outside it.
pub fn shape(kind: &str, lobes: usize, x: f32, y: f32) -> Option<f32> {
    let lobes = lobes.max(1);
    match kind {
        "pointed" => {
            let half = (std::f32::consts::PI * y.powf(0.75)).sin().max(0.0) * 0.62;
            (x.abs() <= half).then_some(y)
        }
        "lobed" => {
            // round lobes about the middle, notched where they meet
            let (px, py) = (x * 0.5, y - 0.5);
            let mut best: Option<f32> = None;
            let (out, radius) = if lobes == 1 { (0.0, 0.48) } else { (0.26, 0.23) };
            for k in 0..lobes {
                let (s, c) = (k as f32 / lobes as f32 * std::f32::consts::TAU).sin_cos();
                let (along, aside) = (px * s + py * c, px * c - py * s);
                let wide = radius * (3.0 / lobes as f32).min(1.0);
                if ((along - out) / radius).powi(2) + (aside / wide).powi(2) <= 1.0 {
                    let far = (along / (out + radius)).clamp(0.0, 1.0);
                    best = Some(best.map_or(far, |x| x.max(far)));
                }
            }
            best
        }
        "spray" => {
            let mut best: Option<f32> = None;
            for k in 0..lobes {
                let spread = if lobes == 1 { 0.0 } else { k as f32 / (lobes - 1) as f32 * 2.0 - 1.0 };
                let long = 1.0 - 0.28 * spread.abs();
                let along = y / long;
                // each leans out more toward its tip
                let middle = spread * 0.85 * along.powf(1.5);
                if along <= 1.0 && (x - middle).abs() <= 0.11 * (1.0 - along * 0.85) + 0.02 {
                    best = Some(along);
                }
            }
            best
        }
        // `round`
        _ => (x * x + (y * 2.0 - 1.0).powi(2) <= 1.0).then_some(y),
    }
}
