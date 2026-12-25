//! Small vector helpers on `[f32; 3]`.
pub type V3 = [f32; 3];

pub const UP: V3 = [0.0, 1.0, 0.0];
pub const DOWN: V3 = [0.0, -1.0, 0.0];

/// The whole number at or below `x`, in less time than the standard library takes where the machine has no order for it.
#[inline]
pub fn floor(x: f32) -> i32 {
    let whole = x as i32;
    whole - ((whole as f32) > x) as i32
}

#[inline]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// Unit length, or `fallback` for a vector too short to tell.
pub fn norm_or(a: V3, fallback: V3) -> V3 {
    let l = len(a);
    if l > 1e-6 && l.is_finite() { mul(a, 1.0 / l) } else { fallback }
}

pub fn norm(a: V3) -> V3 {
    norm_or(a, UP)
}

pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    add(a, mul(sub(b, a), t))
}

/// `v` turned by `degrees` round the unit `axis`.
pub fn rotate(v: V3, axis: V3, degrees: f32) -> V3 {
    let (s, c) = degrees.to_radians().sin_cos();
    add(add(mul(v, c), mul(cross(axis, v), s)), mul(axis, dot(axis, v) * (1.0 - c)))
}

/// Some unit vector at right angles to `v`.
pub fn perpendicular(v: V3) -> V3 {
    let other = if v[1].abs() < 0.9 { UP } else { [1.0, 0.0, 0.0] };
    norm(cross(v, other))
}

/// `v` without its part along unit `axis`.
pub fn flatten(v: V3, axis: V3) -> V3 {
    sub(v, mul(axis, dot(v, axis)))
}
