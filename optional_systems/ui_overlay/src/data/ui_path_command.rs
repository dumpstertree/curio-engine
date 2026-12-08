use curio_core::Vector2;

/// One step of a `UiPath`, in absolute coordinates. Quadratic curves and arcs arrive as cubics.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum UiPathCommand {
    MoveTo(Vector2),
    LineTo(Vector2),
    /// first control point, second control point, end point
    CubicTo(Vector2, Vector2, Vector2),
    Close,
}
