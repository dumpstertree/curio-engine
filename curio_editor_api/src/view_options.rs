/// How an `AssetView` shows its drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewOptions {
    /// Names what is looked at: the camera frames the drawing again when it changes, and each view has its own.
    pub key: String,
    /// Frames the camera on the drawing now.
    pub frame: bool,
    /// Turns the camera round slowly.
    pub turntable: bool,
    /// Draws at this many lines and scales the frame up without smoothing, as a low resolution game would.
    pub lines: Option<u32>,
    /// Puts the camera this many metres from what it looks at.
    pub distance: Option<f32>,
    /// Stands the camera at the first place looking at the second, now; the mouse goes on from there.
    pub look: Option<([f32; 3], [f32; 3])>,
    /// The way to the light and its colour; the editor's own light without.
    pub light: Option<([f32; 3], [f32; 3])>,
    /// The wind vegetation sways in, as `ext_rendering::WindClock::uniform` gives it; zeros are still air.
    pub wind: [[f32; 4]; 2],
    /// Draws the edges of every triangle over the frame.
    pub wireframe: bool,
    /// Takes no mouse input, as a small view in a strip.
    pub still: bool,
}

impl ViewOptions {
    pub fn new(key: &str) -> ViewOptions {
        ViewOptions {
            key: key.to_string(),
            frame: false,
            turntable: false,
            lines: None,
            distance: None,
            look: None,
            light: None,
            wind: [[0.0; 4]; 2],
            wireframe: false,
            still: false,
        }
    }
}
