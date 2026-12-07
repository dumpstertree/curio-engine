use crate::UiRect;
use curio_core::Vector2;

/// The Spine animation a ui box plays: which asset, which animation, and how far in.
#[derive(Clone, PartialEq, Debug)]
pub struct UiSpine {
    /// `spine::SpineAsset` uid
    pub asset: i16,
    /// empty plays the asset's first animation (by name)
    pub animation: String,
    /// seconds since the animation started
    pub time: f32,
    pub looping: bool,
}

impl UiSpine {
    pub fn new(asset: i16, animation: &str, time: f32, looping: bool) -> UiSpine {
        UiSpine { asset, animation: animation.to_string(), time, looping }
    }
    /// Where a skeleton-space point (y up) lands in the upright `rect` (y down), with the
    /// animation's `[min_x, min_y, max_x, max_y]` bounds fitted inside it, centred and unstretched.
    pub fn fit(rect: UiRect, bounds: [f32; 4], x: f32, y: f32) -> Vector2 {
        let [min_x, min_y, max_x, max_y] = bounds;
        let (width, height) = (max_x - min_x, max_y - min_y);
        let scale = match (width > 0.0, height > 0.0) {
            (true, true) => (rect.width / width).min(rect.height / height),
            (true, false) => rect.width / width,
            (false, true) => rect.height / height,
            (false, false) => 0.0,
        };
        let centre = Vector2::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        Vector2::new(centre.x + (x - (min_x + max_x) * 0.5) * scale, centre.y - (y - (min_y + max_y) * 0.5) * scale)
    }
}
