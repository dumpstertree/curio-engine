use crate::Shape;

/// What a `near` map is worked out from.
pub struct NearOptions<'a> {
    pub shapes: Vec<&'a Shape>,
    pub blocked_by: Vec<&'a Shape>,
    pub range: f32,
    pub around: bool,
    pub add: bool,
    pub stopped: &'a dyn Fn() -> bool,
}
