use egui_wgpu::wgpu::{Device, Queue, Texture, TextureFormat};

/// Access to the GPU and GPU params on the host system
#[repr(C)]
pub struct Gpu {
    pub device: *const (),
    pub queue: *const (),
    pub capture_texture: *const (),
    pub capture_width: u32,
    pub capture_height: u32,
}
impl Gpu {
    /// The 3D pass and the post-process chain up to tone mapping hold linear light here, so values above 1.0 survive until tone mapping.
    pub const SCENE_COLOR_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
    pub fn device(&self) -> &Device {
        unsafe { &*(self.device as *const Device) }
    }
    pub fn queue(&self) -> &Queue {
        unsafe { &*(self.queue as *const Queue) }
    }
    pub fn capture_texture(&self) -> Option<&Texture> {
        if self.capture_texture.is_null() {
            None
        } else {
            Some(unsafe { &*(self.capture_texture as *const Texture) })
        }
    }
}
