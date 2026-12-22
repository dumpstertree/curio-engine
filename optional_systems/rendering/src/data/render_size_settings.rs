use crate::UpscaleFilter;
use serde::Serialize;

/// The size the 3D frame and its post effects are drawn at, relative to the output it is scaled up to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RenderSizeSettings {
    /// Share of the output's width and height, used while `height` is 0; 1 draws at full size.
    pub scale: f32,
    /// Fixed frame height in pixels, its width following the output's aspect ratio; 0 uses `scale` instead.
    pub height: u32,
    /// How the frame is scaled up to the output when it is smaller.
    pub filter: UpscaleFilter,
}
impl Default for RenderSizeSettings {
    fn default() -> Self {
        RenderSizeSettings { scale: 1.0, height: 0, filter: UpscaleFilter::Nearest }
    }
}
impl RenderSizeSettings {
    /// The 3D frame size for an output of `output` pixels: at least 1x1 and never larger than the output.
    pub fn size_for(&self, output: (u32, u32)) -> (u32, u32) {
        let (width, height) = (output.0.max(1), output.1.max(1));
        let scale = if self.height > 0 {
            self.height as f32 / height as f32
        } else if self.scale.is_finite() {
            self.scale
        } else {
            1.0
        };
        let scale = scale.clamp(0.0, 1.0);
        let side = |full: u32| ((full as f32 * scale).round() as u32).clamp(1, full);
        let size = (side(width), side(height));
        // a fixed height is kept exactly, so the line count does not drift with rounding
        if self.height > 0 { (size.0, self.height.min(height)) } else { size }
    }
}
