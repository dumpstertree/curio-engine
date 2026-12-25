//! Turning a piece the way it is meant to lie.
use crate::shape::solid::Solid;
use design_core::maths::{V3, cross, dot, len, mul, rotate};

/// The solid's own axes, from the longest side to the shortest.
pub fn axis_order(solid: &Solid) -> [usize; 3] {
    let (lo, hi) = solid.bounds();
    let mut order = [0, 1, 2];
    order.sort_by(|a, b| (hi[*b] - lo[*b]).total_cmp(&(hi[*a] - lo[*a])));
    order
}

/// Axes that stand the solid's axis `up` upright, `over` the other way up, with the longer of the others along `way`.
/// `order` is the axes from the longest to the shortest.
pub fn rest_axes(up: usize, over: bool, way: V3, order: [usize; 3]) -> [V3; 3] {
    let long = order.into_iter().find(|x| *x != up).unwrap_or(0);
    let other = 3 - up - long;
    let mut axes = [[0.0; 3]; 3];
    axes[up] = [0.0, if over { -1.0 } else { 1.0 }, 0.0];
    axes[long] = way;
    // a turn and never a mirror image
    let turn = if (long + 1) % 3 == up { 1.0 } else { -1.0 };
    axes[other] = mul(cross(axes[long], axes[up]), turn);
    axes
}

/// `axes` tipped as the upright is tipped to `normal`.
pub fn tilted(axes: [V3; 3], normal: V3) -> [V3; 3] {
    let up = [0.0, 1.0, 0.0];
    let round = cross(up, normal);
    let sine = len(round);
    if sine < 1e-5 {
        return axes;
    }
    let degrees = sine.atan2(dot(up, normal)).to_degrees();
    axes.map(|x| rotate(x, mul(round, 1.0 / sine), degrees))
}
