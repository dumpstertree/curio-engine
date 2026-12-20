use curio_core::{Ledger, Services};
use std::sync::Arc;

use egui_wgpu::wgpu::{Device, Extent3d, RenderPassTimestampWrites, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor};

use crate::gpu_pass_timer::GpuPassTimer;
use crate::render_feature_post_processes::{
    render_feature_post_process_ambient_occlusion::RenderFeaturePostProcessAmbientOcclusion, render_feature_post_process_anti_aliasing::RenderFeaturePostProcessAntiAliasing, render_feature_post_process_bloom::RenderFeaturePostProcessBloom,
    render_feature_post_process_color::RenderFeaturePostProcessColor, render_feature_post_process_copy::RenderFeaturePostProcessCopy, render_feature_post_process_fog::RenderFeaturePostProcessFog, render_feature_post_process_kuwahara::RenderFeaturePostProcessKuwahara,
    render_feature_post_process_sobel_outline::RenderFeaturePostProcessOutline,
};

pub trait RenderFeaturePostProcess {
    /// Shown in the GPU profile as `post <name>`.
    fn name(&self) -> &'static str;
    /// Reads this frame's settings from the first seat's ledger; false skips the feature this frame.
    fn prepare(&mut self, _ledger: Option<&Ledger>) -> bool {
        true
    }
    fn render(&mut self, encoder: &mut egui_wgpu::wgpu::CommandEncoder, input_view: &TextureView, output_view: &TextureView, source: PostProcessSource, timestamp_writes: Option<RenderPassTimestampWrites>);
}

#[derive(Clone, Copy, Debug)]
pub enum PostProcessSource {
    Offscreen,
    ViewA,
    ViewB,
}

pub struct RenderFeaturePostProcessHelper {
    pp_resource: PostProcessResources,
    features: Vec<Box<dyn RenderFeaturePostProcess>>,
    // writes the output on frames where every feature is off
    copy: Box<RenderFeaturePostProcessCopy>,
}

impl RenderFeaturePostProcessHelper {
    pub fn new(offscreen_view: &TextureView, scene_depth_view: &TextureView, (width, height): (u32, u32)) -> RenderFeaturePostProcessHelper {
        println!("pp");
        let s = Services::get();
        let device = Arc::new(s.gpu.device().clone());

        let format = TextureFormat::Rgba8UnormSrgb; // TextureFormat added to GpuHandle

        let pp_resource = PostProcessResources::new(device.clone(), width, height, format);

        let features: Vec<Box<dyn RenderFeaturePostProcess>> = vec![
            // first, so the outline and fog draw over the darkened frame rather than being darkened
            RenderFeaturePostProcessAmbientOcclusion::new(device.clone(), format, &pp_resource, scene_depth_view, offscreen_view, (width, height)),
            // RenderFeaturePostProcessKuwahara::new(device.clone(), format, &pp_resource, scene_depth_view, offscreen_view),
            RenderFeaturePostProcessOutline::new(device.clone(), format, &pp_resource, scene_depth_view, offscreen_view),
            RenderFeaturePostProcessFog::new(device.clone(), format, &pp_resource, scene_depth_view, offscreen_view),
            // last, so its glow also spreads over the fog
            RenderFeaturePostProcessBloom::new(device.clone(), format, &pp_resource, offscreen_view, (width, height)),
            // after every effect that adds light, so the grade sees the whole frame
            RenderFeaturePostProcessColor::new(device.clone(), format, &pp_resource, offscreen_view),
            // last, so it smooths the edges as they will be shown, after the grade
            RenderFeaturePostProcessAntiAliasing::new(device.clone(), format, &pp_resource, offscreen_view),
        ];

        let copy = RenderFeaturePostProcessCopy::new(device.clone(), format, offscreen_view);

        RenderFeaturePostProcessHelper { pp_resource, features, copy }
    }

    pub fn draw_post_features(&mut self, encoder: &mut egui_wgpu::wgpu::CommandEncoder, input_view: &TextureView, output_view: &TextureView, ledger: Option<&Ledger>, timer: &mut GpuPassTimer) {
        let mut src = input_view;
        let mut ping = &self.pp_resource.view_a;
        let mut pong = &self.pp_resource.view_b;
        let mut current_source = PostProcessSource::Offscreen;
        let mut active: Vec<&mut Box<dyn RenderFeaturePostProcess>> = self
            .features
            .iter_mut()
            .filter_map(|f| if f.prepare(ledger) { Some(f) } else { None })
            .collect();
        let post_features_len = active.len();
        if post_features_len == 0 {
            let timestamp_writes = timer.pass(&format!("post {}", self.copy.name()));
            self.copy
                .render(encoder, input_view, output_view, PostProcessSource::Offscreen, timestamp_writes);
            return;
        }

        for (i, feature) in active.iter_mut().enumerate() {
            let is_last = i == post_features_len - 1;
            let target = if is_last { output_view } else { ping };

            let timestamp_writes = timer.pass(&format!("post {}", feature.name()));
            feature.render(encoder, src, target, current_source, timestamp_writes);

            if !is_last {
                src = target;
                current_source = match current_source {
                    PostProcessSource::Offscreen => PostProcessSource::ViewA,
                    PostProcessSource::ViewA => PostProcessSource::ViewB,
                    PostProcessSource::ViewB => PostProcessSource::ViewA,
                };
                std::mem::swap(&mut ping, &mut pong);
            }
        }
    }
}

pub struct PostProcessResources {
    // pub texture_a: egui_wgpu::wgpu::Texture,
    pub view_a: TextureView,
    // pub texture_b: egui_wgpu::wgpu::Texture,
    pub view_b: TextureView,
}

impl PostProcessResources {
    pub fn new(device: Arc<Device>, width: u32, height: u32, format: TextureFormat) -> Self {
        let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
        let desc = |label| TextureDescriptor {
            label: Some(label),
            size: Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        };

        let texture_a = device.create_texture(&desc("post A"));
        let view_a = texture_a.create_view(&TextureViewDescriptor::default());
        let texture_b = device.create_texture(&desc("post B"));
        let view_b = texture_b.create_view(&TextureViewDescriptor::default());

        Self { view_a, view_b }
        // Self { texture_a, view_a, texture_b, view_b }
    }
}
