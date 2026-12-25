//! Only sums, products and square roots, which every machine rounds the same way, so a seed gives the same result everywhere.
//! The standard library's `sin`, `atan2` and `hypot` do not promise that.

pub fn length(x: f32, z: f32) -> f32 {
    (x * x + z * z).sqrt()
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn atan(x: f64) -> f64 {
    // halved twice, where a short series is exact enough for f32
    let half = |x: f64| x / (1.0 + (1.0 + x * x).sqrt());
    let y = half(half(x));
    let s = y * y;
    let series = 1.0 - s * (1.0 / 3.0 - s * (1.0 / 5.0 - s * (1.0 / 7.0 - s * (1.0 / 9.0 - s * (1.0 / 11.0 - s * (1.0 / 13.0 - s / 15.0))))));
    4.0 * y * series
}

/// The angle of a slope that rises `x` for each 1 along, in degrees.
pub fn slope_degrees(x: f32) -> f32 {
    if x.is_finite() { atan(x as f64).to_degrees() as f32 } else { 90.0 }
}

/// The turn that faces the way (`x`, `z`), in degrees: 0 faces +z and 90 faces +x.
pub fn facing(x: f32, z: f32) -> f32 {
    if x == 0.0 && z == 0.0 {
        return 0.0;
    }
    let (x, z) = (x as f64, z as f64);
    let angle = if x.abs() <= z.abs() {
        let a = atan(x / z);
        if z > 0.0 { a } else { a + std::f64::consts::PI }
    } else {
        let a = std::f64::consts::FRAC_PI_2 - atan(z / x);
        if x > 0.0 { a } else { a + std::f64::consts::PI }
    };
    wrap(angle.to_degrees() as f32)
}

/// Within 0 to 360.
pub fn wrap(degrees: f32) -> f32 {
    let x = degrees - (degrees / 360.0).floor() * 360.0;
    if x >= 360.0 { 0.0 } else { x }
}
