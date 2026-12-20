use curio_core::Color;
use serde::Serialize;

/// The painterly look shared by every painterly material; the defaults are the 25 Nov settings export.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PainterlySettings {
    /// Strokes per object-space unit.
    pub stroke_density: f32,
    /// Random spread (0..1) in each stroke's size and position.
    pub stroke_variance: f32,
    /// Random turn per stroke on top of the UV2 direction, in radians (0.4 is about +-11 degrees).
    pub direction_offset: f32,
    /// Turns the whole UV2 direction field, in radians.
    pub direction_rotation: f32,
    /// How strongly UV2 stretch changes stroke length and width: 0 ignores it, 1 follows it fully.
    pub stretch_amount: f32,
    /// How fully a stroke takes the one normal picked at its centre: 0 smooth shading, 1 flat per stroke.
    pub facet_amount: f32,
    /// How fully a stroke fills with the palette colour picked at its centre: 0 per-pixel palette, 1 one colour per stroke.
    pub color_smear: f32,
    /// Per-stroke value and hue nudge.
    pub color_shift: f32,
    /// Softens the lit-to-dark falloff: 0 is plain diffuse.
    pub light_wrap: f32,
    /// 0 is smooth per-pixel light, 1 is three flat bands per stroke.
    pub per_stroke_light: f32,
    /// The colour unlit surfaces fall to; alpha is ignored.
    pub shadow_tint: Color,
    /// Multiplies the lights' colour on lit surfaces; alpha is ignored.
    pub light_tint: Color,
}
impl Default for PainterlySettings {
    fn default() -> Self {
        PainterlySettings {
            stroke_density: 1.55,
            stroke_variance: 0.73,
            direction_offset: 0.4,
            direction_rotation: 0.0,
            stretch_amount: 0.49,
            facet_amount: 1.0,
            color_smear: 1.0,
            color_shift: 0.42,
            light_wrap: 0.57,
            per_stroke_light: 0.5,
            shadow_tint: Color::new_01(0.16, 0.15, 0.21, 1.0),
            light_tint: Color::new_01(1.0, 0.97, 0.9, 1.0),
        }
    }
}
