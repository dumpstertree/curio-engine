use curio_core::{Gpu, Ledger, Services};
use std::sync::Arc;

use egui_wgpu::wgpu::{BindGroupLayout, Device, Extent3d, RenderPassTimestampWrites, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor};

use crate::gpu_pass_timer::GpuPassTimer;
use crate::post_process_seats::PostProcessSeats;
use crate::render_feature_post_processes::{
    render_feature_post_process_ambient_occlusion::RenderFeaturePostProcessAmbientOcclusion, render_feature_post_process_anti_aliasing::RenderFeaturePostProcessAntiAliasing, render_feature_post_process_bloom::RenderFeaturePostProcessBloom,
    render_feature_post_process_color::RenderFeaturePostProcessColor, render_feature_post_process_color_depth::RenderFeaturePostProcessColorDepth, render_feature_post_process_copy::RenderFeaturePostProcessCopy, render_feature_post_process_fog::RenderFeaturePostProcessFog,
    render_feature_post_process_fog_scattering::RenderFeaturePostProcessFogScattering, render_feature_post_process_global_illumination::RenderFeaturePostProcessGlobalIllumination, render_feature_post_process_kuwahara::RenderFeaturePostProcessKuwahara,
    render_feature_post_process_sobel_outline::RenderFeaturePostProcessOutline, render_feature_post_process_sun_shafts::RenderFeaturePostProcessSunShafts, render_feature_post_process_vignette::RenderFeaturePostProcessVignette,
};

pub trait RenderFeaturePostProcess {
    /// Shown in the GPU profile as `post <name>`.
    fn name(&self) -> &'static str;
    /// Called before `prepare` with every seat, for features that draw per seat.
    fn prepare_seats(&mut self, _seats: &PostProcessSeats) {}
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

// what the chain hands to the output view: the swapchain, the editor preview and headless capture are all this format
pub(crate) const DISPLAY_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

pub struct RenderFeaturePostProcessHelper {
    // ping-pong targets in the scene format, for the effects before tone mapping
    scene_resource: PostProcessResources,
    // ping-pong targets in the display format, for the effects after tone mapping
    display_resource: PostProcessResources,
    // read and write linear light above 1.0
    scene_features: Vec<Box<dyn RenderFeaturePostProcess>>,
    // tone mapping: the step from the scene targets to the display targets
    tone: Box<RenderFeaturePostProcessColor>,
    // see the displayable 0..1 frame, as before the scene target was float
    display_features: Vec<Box<dyn RenderFeaturePostProcess>>,
    // takes tone mapping's place on frames where it is off, so the frame clamps at 1.0 as before
    copy: Box<RenderFeaturePostProcessCopy>,
}

impl RenderFeaturePostProcessHelper {
    pub fn new(offscreen_view: &TextureView, scene_depth_view: &TextureView, shadow_layout: &BindGroupLayout, (width, height): (u32, u32)) -> RenderFeaturePostProcessHelper {
        println!("pp");
        let s = Services::get();
        let device = Arc::new(s.gpu.device().clone());

        let scene = Gpu::SCENE_COLOR_FORMAT;
        let scene_resource = PostProcessResources::new(device.clone(), width, height, scene);
        let display_resource = PostProcessResources::new(device.clone(), width, height, DISPLAY_FORMAT);

        let scene_features: Vec<Box<dyn RenderFeaturePostProcess>> = vec![
            // first, so the outline and fog draw over the darkened frame rather than being darkened
            RenderFeaturePostProcessAmbientOcclusion::new(device.clone(), scene, &scene_resource, scene_depth_view, offscreen_view, (width, height)),
            // after ambient occlusion, so creases send less bounce, and before fog, so the bounced light is fogged with the surface it lands on
            RenderFeaturePostProcessGlobalIllumination::new(device.clone(), scene, &scene_resource, scene_depth_view, offscreen_view, (width, height)),
            // RenderFeaturePostProcessKuwahara::new(device.clone(), scene, &scene_resource, scene_depth_view, offscreen_view),
            RenderFeaturePostProcessOutline::new(device.clone(), scene, &scene_resource, scene_depth_view, offscreen_view),
            RenderFeaturePostProcessFog::new(device.clone(), scene, &scene_resource, scene_depth_view, offscreen_view),
            // right after fog, so it blurs the fogged frame, and before bloom, so the glow is not blurred twice
            RenderFeaturePostProcessFogScattering::new(device.clone(), scene, &scene_resource, scene_depth_view, offscreen_view, (width, height)),
            // after the fog and its scattering, which would otherwise blur or fog the shafts again, and before bloom so bright shafts glow
            RenderFeaturePostProcessSunShafts::new(device.clone(), scene, &scene_resource, scene_depth_view, offscreen_view, shadow_layout, (width, height)),
            // last, so its glow also spreads over the fog
            RenderFeaturePostProcessBloom::new(device.clone(), scene, &scene_resource, offscreen_view, (width, height)),
        ];
        // after every effect that adds light, so the grade sees the whole frame
        let tone = RenderFeaturePostProcessColor::new(device.clone(), DISPLAY_FORMAT, &scene_resource, offscreen_view);
        let display_features: Vec<Box<dyn RenderFeaturePostProcess>> = vec![
            // after tone mapping, so its strength does not depend on the exposure
            RenderFeaturePostProcessVignette::new(device.clone(), DISPLAY_FORMAT, &display_resource, offscreen_view),
            // after the grade, so it smooths the edges as they will be shown
            RenderFeaturePostProcessAntiAliasing::new(device.clone(), DISPLAY_FORMAT, &display_resource, offscreen_view),
            // after anti-aliasing, whose blend would smear the dither and leave values between the levels
            RenderFeaturePostProcessColorDepth::new(device.clone(), DISPLAY_FORMAT, &display_resource, offscreen_view),
        ];
        let copy = RenderFeaturePostProcessCopy::new(device.clone(), DISPLAY_FORMAT, &scene_resource, offscreen_view);

        RenderFeaturePostProcessHelper {
            scene_resource,
            display_resource,
            scene_features,
            tone,
            display_features,
            copy,
        }
    }

    pub fn draw_post_features(&mut self, encoder: &mut egui_wgpu::wgpu::CommandEncoder, input_view: &TextureView, output_view: &TextureView, seats: &PostProcessSeats, timer: &mut GpuPassTimer) {
        let ledger = seats.ledgers.first();
        let scene: Vec<&mut Box<dyn RenderFeaturePostProcess>> = self
            .scene_features
            .iter_mut()
            .filter_map(|f| {
                f.prepare_seats(seats);
                if f.prepare(ledger) { Some(f) } else { None }
            })
            .collect();
        let display: Vec<&mut Box<dyn RenderFeaturePostProcess>> = self
            .display_features
            .iter_mut()
            .filter_map(|f| if f.prepare(ledger) { Some(f) } else { None })
            .collect();
        let tone: &mut dyn RenderFeaturePostProcess = if self.tone.prepare(ledger) { self.tone.as_mut() } else { self.copy.as_mut() };

        // the scene half never writes the output: the step to display format always follows it
        let (src, source) = Self::run(scene, encoder, input_view, PostProcessSource::Offscreen, &self.scene_resource, None, timer);

        let target = if display.is_empty() { output_view } else { &self.display_resource.view_a };
        let timestamp_writes = timer.pass(&format!("post {}", tone.name()));
        tone.render(encoder, src, target, source, timestamp_writes);

        Self::run(display, encoder, &self.display_resource.view_a, PostProcessSource::ViewA, &self.display_resource, Some(output_view), timer);
    }

    // renders the features in order through the resource's ping-pong targets, the last one into `output` when given; returns where the frame ended up
    fn run<'a>(
        features: Vec<&mut Box<dyn RenderFeaturePostProcess>>,
        encoder: &mut egui_wgpu::wgpu::CommandEncoder,
        mut src: &'a TextureView,
        mut source: PostProcessSource,
        resource: &'a PostProcessResources,
        output: Option<&'a TextureView>,
        timer: &mut GpuPassTimer,
    ) -> (&'a TextureView, PostProcessSource) {
        let len = features.len();
        for (i, feature) in features.into_iter().enumerate() {
            let (target, next) = match (output, i == len - 1) {
                (Some(output), true) => (output, source),
                _ => match source {
                    PostProcessSource::ViewA => (&resource.view_b, PostProcessSource::ViewB),
                    _ => (&resource.view_a, PostProcessSource::ViewA),
                },
            };
            let timestamp_writes = timer.pass(&format!("post {}", feature.name()));
            feature.render(encoder, src, target, source, timestamp_writes);
            src = target;
            source = next;
        }
        (src, source)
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
