/// What happened in an `AssetView` this frame.
pub struct ViewResponse {
    pub response: egui::Response,
    /// Where the camera is, and the place it looks at.
    pub camera: ([f32; 3], [f32; 3]),
    /// The `DrawnMesh::object` of what was clicked.
    pub picked: Option<usize>,
    /// From world space to the view's rect, for drawing over it: points in front of the camera only.
    pub to_screen: Box<dyn Fn([f32; 3]) -> Option<egui::Pos2>>,
}
