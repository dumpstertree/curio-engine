use crate::Services;
use egui_wgpu::wgpu::{ShaderModule, ShaderModuleDescriptor, ShaderSource};
use std::sync::{Arc, LazyLock};

/// All Shaders built into CurioEngine
pub struct Shaders {}
impl Shaders {
    pub fn lit() -> Arc<ShaderModule> {
        LIT.clone()
    }
    pub fn unlit() -> Arc<ShaderModule> {
        UNLIT.clone()
    }
    pub fn vegetation() -> Arc<ShaderModule> {
        VEGETATION.clone()
    }
    /// The lit shader's text: what it shares with the vegetation shader, then its own.
    pub fn lit_source() -> &'static str {
        concat!(include_str!("../../../assets/built_in/shader_module/lit_common.wgsl"), include_str!("../../../assets/built_in/shader_module/lit.wgsl"))
    }
    /// The vegetation shader's text, for whoever makes a module of it on a device of their own, as the editor's views do.
    pub fn vegetation_source() -> &'static str {
        concat!(
            include_str!("../../../assets/built_in/shader_module/lit_common.wgsl"),
            include_str!("../../../assets/built_in/shader_module/wind.wgsl"),
            include_str!("../../../assets/built_in/shader_module/vegetation.wgsl")
        )
    }
    pub fn particle() -> Arc<ShaderModule> {
        PARTICLE.clone()
    }
}
static LIT: LazyLock<Arc<ShaderModule>> = LazyLock::new(|| {
    Arc::new(
        Services::get()
            .gpu
            .device()
            .create_shader_module(ShaderModuleDescriptor {
                label: Some("Lit Shader"),
                source: ShaderSource::Wgsl(Shaders::lit_source().into()),
            }),
    )
});
static UNLIT: LazyLock<Arc<ShaderModule>> = LazyLock::new(|| {
    Arc::new(
        Services::get()
            .gpu
            .device()
            .create_shader_module(ShaderModuleDescriptor {
                label: Some("Lit Shader"),
                source: ShaderSource::Wgsl(include_str!("../../../assets/built_in/shader_module/unlit.wgsl").into()),
            }),
    )
});
static VEGETATION: LazyLock<Arc<ShaderModule>> = LazyLock::new(|| {
    Arc::new(
        Services::get()
            .gpu
            .device()
            .create_shader_module(ShaderModuleDescriptor {
                label: Some("Vegetation Shader"),
                source: ShaderSource::Wgsl(Shaders::vegetation_source().into()),
            }),
    )
});
static PARTICLE: LazyLock<Arc<ShaderModule>> = LazyLock::new(|| {
    Arc::new(
        Services::get()
            .gpu
            .device()
            .create_shader_module(ShaderModuleDescriptor {
                label: Some("Particle Shader"),
                source: ShaderSource::Wgsl(include_str!("../../../assets/built_in/shader_module/particle.wgsl").into()),
            }),
    )
});
