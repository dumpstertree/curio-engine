use egui_wgpu::wgpu::{CommandEncoder, Texture, TextureView};

use crate::{engine::serialization::plugin_group_state::CurioState, input::axis_code::AxisCode, ButtonCode, ButtonPressed, FrameProfile, Vector3};

/// Base trait that an object needs to implement to be a Curio.
/// Handles propogating external events into the Curio such as Application, Window and Input events.
pub trait CurioCommon {
    // application
    fn update(&mut self) {}
    // window
    fn window_opened(&mut self) {}
    fn window_closed(&mut self) {}
    fn window_resized(&mut self) {}
    fn window_moved(&mut self) {}
    fn window_focused(&mut self, _is_focused: bool) {}
    fn window_occluded(&mut self, _is_occluded: bool) {}
    // input
    fn input_axis(&mut self, _axis: AxisCode, _state: Vector3) {}
    fn input_button(&mut self, _button: ButtonCode, _state: ButtonPressed) {}
    // serialize
    fn serializable(&self) -> CurioState;
    // rendering
    fn render(&mut self, output_texture: &Texture, output_view: &TextureView, encoder: &mut CommandEncoder);
    /// Called by the host after it submitted the encoder `render` filled.
    fn render_submitted(&mut self) {}
    // profiling
    /// Where the CPU time of the latest frame (its `update` and any `render` after it) went, with any GPU pass times that arrived.
    fn profile(&self) -> FrameProfile {
        FrameProfile::default()
    }
}
