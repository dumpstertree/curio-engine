use serde::Serialize;

/// How strongly FXAA finds and smooths edges; the defaults are FXAA's own "quality" preset.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct AntiAliasingSettings {
    /// Local contrast, as a share of the brightest neighbour, an edge needs before it is smoothed; lower smooths more edges.
    pub edge_threshold: f32,
    /// Contrast below which dark areas are never smoothed, so noise in the shadows stays sharp.
    pub edge_threshold_min: f32,
    /// How much single-pixel detail (thin lines, specks) is softened, 0 off to 1 full.
    pub subpixel: f32,
}
impl Default for AntiAliasingSettings {
    fn default() -> Self {
        AntiAliasingSettings {
            edge_threshold: 0.125,
            edge_threshold_min: 0.0312,
            subpixel: 0.75,
        }
    }
}
