use curio_core::Vector2;

/// What a Vector box fills: SVG path data in a `view`-sized space, stretched over the box.
#[derive(Clone, PartialEq, Debug)]
pub struct UiVector {
    pub path: String,
    pub even_odd: bool,
    /// the size the path's coordinates span, usually the node's authored width and height
    pub view: Vector2,
}

impl UiVector {
    pub fn new(path: &str, even_odd: bool, view: Vector2) -> UiVector {
        UiVector { path: path.to_string(), even_odd, view }
    }
}
