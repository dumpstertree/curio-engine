/// Where a composition's `UiNode` was drawn, for click selection and the selection outline.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewUiBox {
    /// child indices from the composition root, as the prefab editor addresses objects
    pub path: Vec<usize>,
    /// top-left, top-right, bottom-right, bottom-left, in ui pixels (`PreviewReport::viewport`)
    pub corners: [[f32; 2]; 4],
    /// paint order: higher draws on top
    pub depth: f32,
}
impl PreviewUiBox {
    /// Is a point (ui pixels) inside the box as drawn? Works for turned boxes too.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let mut sign = 0.0f32;
        for i in 0..4 {
            let a = self.corners[i];
            let b = self.corners[(i + 1) % 4];
            let cross = (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            if cross != 0.0 {
                if sign != 0.0 && cross.signum() != sign {
                    return false;
                }
                sign = cross.signum();
            }
        }
        true
    }
}
