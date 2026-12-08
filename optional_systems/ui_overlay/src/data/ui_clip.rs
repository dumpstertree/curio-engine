use crate::UiRect;
use curio_core::Vector2;

/// The convex region a ui node may paint in: the turned boxes of its clipping
/// ancestors, intersected. Points run around the edge in either winding; none means nothing shows.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct UiClip {
    pub points: Vec<Vector2>,
}

impl UiClip {
    pub fn new(points: Vec<Vector2>) -> UiClip {
        UiClip { points }
    }
    /// The box `rect` as drawn, scaled then turned `rotation` radians about its centre.
    pub fn of_box(rect: UiRect, rotation: f32, scale: Vector2) -> UiClip {
        UiClip::new(rect.turned_corners(rotation, scale).to_vec())
    }
    /// Does it hide everything (no points, or no area)?
    pub fn is_empty(&self) -> bool {
        self.winding() == 0.0
    }
    /// The region both this and `other` cover.
    pub fn intersect(&self, other: &UiClip) -> UiClip {
        UiClip::new(self.cut(other.points.clone(), |p| *p, Vector2::lerp))
    }
    /// Is a point inside the region (edges included)?
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let winding = self.winding();
        if winding == 0.0 {
            return false;
        }
        let point = Vector2::new(x, y);
        (0..self.points.len()).all(|index| self.side(index, point) * winding >= -0.001)
    }
    /// The same region with every point moved by `map`, which must keep straight lines straight.
    pub fn mapped(&self, map: impl Fn(Vector2) -> Vector2) -> UiClip {
        UiClip::new(self.points.iter().map(|p| map(*p)).collect())
    }
    /// The part of convex `polygon` inside the region, its vertices carried along each cut edge by `lerp`.
    pub fn cut<T: Clone>(&self, polygon: Vec<T>, position: impl Fn(&T) -> Vector2, lerp: impl Fn(T, T, f32) -> T) -> Vec<T> {
        let winding = self.winding();
        if winding == 0.0 {
            return Vec::new();
        }
        let mut kept = polygon;
        for edge in 0..self.points.len() {
            if kept.is_empty() {
                break;
            }
            // Sutherland-Hodgman: keep what lies on the inner side of this edge
            let mut next = Vec::with_capacity(kept.len() + 1);
            for index in 0..kept.len() {
                let start = kept[index].clone();
                let end = kept[(index + 1) % kept.len()].clone();
                let start_side = self.side(edge, position(&start)) * winding;
                let end_side = self.side(edge, position(&end)) * winding;
                if (start_side >= 0.0) != (end_side >= 0.0) {
                    next.push(lerp(start.clone(), end.clone(), start_side / (start_side - end_side)));
                }
                if end_side >= 0.0 {
                    next.push(end);
                }
            }
            kept = next;
        }
        kept
    }

    // twice the signed area, as a sign: 1 or -1 by winding, 0 when the region has no area
    fn winding(&self) -> f32 {
        let count = self.points.len();
        if count < 3 {
            return 0.0;
        }
        let mut area = 0.0;
        for index in 0..count {
            let a = self.points[index];
            let b = self.points[(index + 1) % count];
            area += a.x * b.y - b.x * a.y;
        }
        if !area.is_finite() || area.abs() < 1e-9 { 0.0 } else { area.signum() }
    }
    // which side of edge `index` the point is on, scaled by the edge's length
    fn side(&self, index: usize, point: Vector2) -> f32 {
        let a = self.points[index];
        let b = self.points[(index + 1) % self.points.len()];
        (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x)
    }
}
