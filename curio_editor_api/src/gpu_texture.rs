use std::any::Any;
use std::sync::Arc;

/// A texture on the editor's GPU device, which a plugin with an `EngineLink` makes its textures on.
#[derive(Clone)]
pub struct GpuTexture {
    view: *const (),
    _owner: Arc<dyn Any + Send + Sync>,
}

impl GpuTexture {
    /// # Safety
    /// `view` points to a `wgpu::TextureView` that stays in place for as long as `owner` lives.
    pub unsafe fn new(view: *const (), owner: Arc<dyn Any + Send + Sync>) -> GpuTexture {
        GpuTexture { view, _owner: owner }
    }

    pub fn view(&self) -> *const () {
        self.view
    }
}
