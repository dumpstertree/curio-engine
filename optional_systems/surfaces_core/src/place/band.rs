/// A length of a column: from `y[0]` to `y[1]` metres over its foot, its outline `scale[0]` as large at the bottom and
/// `scale[1]` at the top.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Band {
    pub y: [f32; 2],
    pub scale: [f32; 2],
}
