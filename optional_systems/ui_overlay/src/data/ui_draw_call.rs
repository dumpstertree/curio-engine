use crate::UiClip;
use crate::UiKind;
use crate::UiRect;
use crate::UiSpine;
use crate::UiVector;
use curio_core::{Color, Vector2};
use gameplay::form_guid::FormGuid;

/// One painted box in the UI overlay, produced every frame by the
/// `update_ui_layout` habit and consumed by `UiOverlayPass`.
#[derive(Clone, PartialEq, Debug)]
pub struct UiDrawCall {
    /// the upright box in pixels; its centre is where the turned box sits on screen
    pub rect: UiRect,
    /// radians, counter-clockwise on screen, about the rect's centre
    pub rotation: f32,
    /// applied about the rect's centre before the rotation
    pub scale: Vector2,
    /// hover/click feedback is already folded in
    pub color: Color,
    pub kind: UiKind,
    /// painter's order within the screen, from `Transform3D.position.z` — lower draws first
    pub depth: f32,
    /// label painted from the shared font atlas inside this box. Empty
    /// means no text; monospace lays out one advance per character
    pub text: String,
    /// glyph height in pixels — the atlas's native cells are 12 px. 0
    /// means "don't paint text"
    pub font_size: f32,
    /// texture asset uid an Image box paints, tinted by `color`; None paints it flat
    pub image: Option<i16>,
    /// the animation a Spine box plays; None paints nothing
    pub spine: Option<UiSpine>,
    /// the path a Vector box fills; None paints nothing
    pub vector: Option<UiVector>,
    /// the region it may paint in, from its clipping ancestors; None paints it whole
    pub clip: Option<UiClip>,
    /// which taffy node produced this, for hit-test/debug tooling
    pub instance_id: FormGuid,
    /// pre-order index in the ui tree (parents before children, siblings in author order); breaks depth ties
    pub order: u32,
}

impl UiDrawCall {
    pub fn new(rect: UiRect, color: Color, kind: UiKind, depth: f32, text: String, font_size: f32, instance_id: FormGuid, order: u32) -> UiDrawCall {
        UiDrawCall {
            rect,
            rotation: 0.0,
            scale: Vector2::one(),
            color,
            kind,
            depth,
            text,
            font_size,
            image: None,
            spine: None,
            vector: None,
            clip: None,
            instance_id,
            order,
        }
    }
    pub fn turned(mut self, rotation: f32, scale: Vector2) -> UiDrawCall {
        self.rotation = rotation;
        self.scale = scale;
        self
    }
    pub fn with_image(mut self, image: Option<i16>) -> UiDrawCall {
        self.image = image;
        self
    }
    pub fn with_spine(mut self, spine: Option<UiSpine>) -> UiDrawCall {
        self.spine = spine;
        self
    }
    pub fn with_vector(mut self, vector: Option<UiVector>) -> UiDrawCall {
        self.vector = vector;
        self
    }
    pub fn with_clip(mut self, clip: Option<UiClip>) -> UiDrawCall {
        self.clip = clip;
        self
    }
    /// The box's four on-screen corners in pixels: top-left, top-right, bottom-right, bottom-left.
    pub fn corners(&self) -> [Vector2; 4] {
        self.rect.turned_corners(self.rotation, self.scale)
    }
    /// Is a screen-space point inside the box as it is drawn, and not clipped away?
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.rect.contains_turned(x, y, self.rotation, self.scale) && self.clip.as_ref().is_none_or(|clip| clip.contains(x, y))
    }
    /// Does it paint a flat box when nothing else (image, spine, vector) covers it? A Text leaf never does: its colour is its ink.
    pub fn paints_box(&self) -> bool {
        self.kind != UiKind::Text
    }
    /// Does it paint glyphs from its label?
    pub fn paints_glyphs(&self) -> bool {
        !self.text.is_empty() && self.font_size > 0.0
    }
}
