mod camera_rendering_components;
mod cutout_shadows;
mod egui_app_state;
mod egui_tools;
mod gpu_pass_readback;
mod gpu_pass_timer;
mod point_shadow_atlas;
mod point_shadow_system;
mod post_process_seats;
mod render_feature_2d;
mod shadow_camera;
mod shadow_map;
mod shadow_system;
mod render_feature_2ds {
    pub mod render_feature_draw_ui;
}
mod render_feature_3d;
mod render_feature_3ds {
    pub mod mesh_batch;
    pub mod particle_gpu_instance;
    pub mod render_feature_draw_gizmos;
    pub mod render_feature_draw_mesh;
    pub mod render_feature_draw_particles;
}
mod render_feature_post_process;
mod render_feature_upscale;
mod render_feature_post_processes {
    pub mod blur_pyramid;
    pub mod render_feature_post_process_ambient_occlusion;
    pub mod render_feature_post_process_anti_aliasing;
    pub mod render_feature_post_process_bloom;
    pub mod render_feature_post_process_color;
    pub mod render_feature_post_process_color_depth;
    pub mod render_feature_post_process_copy;
    pub mod render_feature_post_process_fog;
    pub mod render_feature_post_process_fog_scattering;
    pub mod render_feature_post_process_global_illumination;
    pub mod render_feature_post_process_kuwahara;
    pub mod render_feature_post_process_sobel_outline;
    pub mod render_feature_post_process_sun_shafts;
    pub mod render_feature_post_process_vignette;
}
// use crate::render_feature_2d::RenderFeature2DHelper;
use crate::gpu_pass_timer::GpuPassTimer;
use crate::post_process_seats::PostProcessSeats;
use crate::render_feature_3d::RenderFeature3DHelper;
use crate::render_feature_post_process::{PostProcessResources, RenderFeaturePostProcessHelper};
use crate::render_feature_upscale::RenderFeatureUpscale;
use crate::shadow_system::ShadowSystem;
use curio_core::{Nerve, Services};
// use curio_core::built_in::record::sys_record_rendering::SysRecordRendering;
use curio_core::{Formation, GraphicsMapping};
use curio_core::{GpuProfile, Ledger, PluginCommon, TextureAsset};
use egui_wgpu::wgpu::{Texture, TextureView};
use ext_rendering::{SysRecordRenderSize, UpscaleFilter};
use ui_overlay::{SysRecordUi, UiOverlayPass};
use winit::event::WindowEvent;

pub struct SystemComponentDefaultGraphics {
    shadow_system: ShadowSystem,
    // offscreen_texture: Texture,
    offscreen_view: TextureView,
    // written by the 3D pass and read by ambient occlusion, so it lives beside offscreen_view
    scene_depth: TextureAsset,
    // size of offscreen_view and the post-process targets: the capture size, shrunk by SysRecordRenderSize
    target_size: (u32, u32),
    // Some while target_size is smaller than the capture size; the chain then ends here and is stretched to the output
    upscale: Option<RenderFeatureUpscale>,
    // render_feature_2d_helper: RenderFeature2DHelper,
    render_feature_3d_helper: RenderFeature3DHelper,
    render_feature_pp_helper: RenderFeaturePostProcessHelper,
    // ECS UI boxes (taffy layout habit) drawn over the swapchain
    ui_overlay_pass: UiOverlayPass,
    graphics_mappings: Vec<GraphicsMapping>,
    gpu_pass_timer: GpuPassTimer,
    is_dirty: bool,
}

impl PluginCommon for SystemComponentDefaultGraphics {
    fn order(&self) -> i32 {
        9000
    }
    fn name(&self) -> String {
        "Graphics".to_owned()
    }
    fn render(&mut self, output_texture: &Texture, output_view: &TextureView, mut encoder: &mut egui_wgpu::wgpu::CommandEncoder, ledger: &mut Vec<Ledger>, _: &mut Vec<Nerve>) {
        // let output_view = output_texture.create_view(&TextureViewDescriptor::default());
        // let device = services().gpu.device();
        // let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
        let render_size = ledger
            .first()
            .map(|x| x.read::<SysRecordRenderSize>().settings)
            .unwrap_or_default();
        self.ensure_target_size(render_size.size_for(Self::capture_size()));
        self.gpu_pass_timer
            .begin_frame(Services::get().gpu.device());

        self.shadow_system
            .draw_seats(&mut encoder, ledger, &self.graphics_mappings, self.target_size, &mut self.gpu_pass_timer);

        let timestamp_writes = self.gpu_pass_timer.pass("3d");
        self.render_feature_3d_helper
            .draw_3d_features(&mut self.graphics_mappings, ledger, &mut encoder, &mut self.offscreen_view, &self.scene_depth, self.target_size, &self.shadow_system, timestamp_writes);

        // post-process offscreen → swapchain
        let seats = PostProcessSeats {
            ledgers: ledger,
            mappings: &self.graphics_mappings,
            shadows: &self.shadow_system,
            size: self.target_size,
        };
        let post_output = self
            .upscale
            .as_ref()
            .map_or(output_view, |x| &x.source_view);
        self.render_feature_pp_helper
            .draw_post_features(&mut encoder, &self.offscreen_view, post_output, &seats, &mut self.gpu_pass_timer);
        if let Some(upscale) = &self.upscale {
            let timestamp_writes = self.gpu_pass_timer.pass(match render_size.filter {
                UpscaleFilter::Nearest => "upscale nearest",
                UpscaleFilter::Linear => "upscale linear",
            });
            upscale.render(&mut encoder, output_view, render_size.filter, timestamp_writes);
        }

        // UI overlay: taffy-resolved boxes over the finished frame
        let timestamp_writes = self.gpu_pass_timer.pass("ui overlay");
        let drew_ui = self
            .ui_overlay_pass
            .draw_ui_overlays_timed(ledger, &mut encoder, &output_view, &self.graphics_mappings, timestamp_writes);
        if !drew_ui {
            self.gpu_pass_timer.unclaim_last();
        }
        self.gpu_pass_timer.end_frame(encoder);

        // ── capture step ────────────────────────────────────────
        // capture AFTER post-processing and 2D — from swapchain, not offscreen
        let s = Services::get();
        if let Some(capture_tex) = s.gpu.capture_texture() {
            let cap_size = capture_tex.size();
            let out_size = output_texture.size();

            let copy_width = cap_size.width.min(out_size.width);
            let copy_height = cap_size.height.min(out_size.height);

            encoder.copy_texture_to_texture(
                egui_wgpu::wgpu::TexelCopyTextureInfo {
                    texture: &output_texture, // ← swapchain, not offscreen
                    mip_level: 0,
                    origin: egui_wgpu::wgpu::Origin3d::ZERO,
                    aspect: egui_wgpu::wgpu::TextureAspect::All,
                },
                egui_wgpu::wgpu::TexelCopyTextureInfo {
                    texture: capture_tex,
                    mip_level: 0,
                    origin: egui_wgpu::wgpu::Origin3d::ZERO,
                    aspect: egui_wgpu::wgpu::TextureAspect::All,
                },
                egui_wgpu::wgpu::Extent3d {
                    width: copy_width,
                    height: copy_height,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    fn render_submitted(&mut self) {
        self.gpu_pass_timer.collect(Services::get().gpu.device());
    }
    fn drain_gpu_profile(&mut self) -> Option<GpuProfile> {
        Some(self.gpu_pass_timer.drain())
    }
    fn init(&mut self, _ledger: &mut Vec<Ledger>) {}
    fn tick(&mut self, _ledger: &mut Vec<Ledger>, _event_queue: &mut Vec<Nerve>) {
        // return;
        // let (output, mut encoder, output_view) = Self::initialize_frame();
        // // shadows
        // self.shadow_system
        //     .ensure_screens(ledger.len(), Matrix4x4::default());
        // for i in 0..ledger.len() {
        //     let state_sun = ledger[i].read::<SysRecordSun>();
        //     if state_sun.cast_shadows {
        //         self.shadow_system
        //             .update_for_screen(i, &state_sun.direction);
        //         self.shadow_system
        //             .render_for_screen(&mut encoder, i, &ledger[i].read::<SysRecordRendering>().draw_calls);
        //     }
        // }

        // self.render_feature_3d_helper
        //     .draw_3d_features(&mut self.graphics_mappings, ledger, &mut encoder, &mut self.offscreen_view, &self.shadow_system);

        // // post-process offscreen → swapchain
        // self.render_feature_pp_helper
        //     .draw_post_features(&mut encoder, &self.offscreen_view, &output_view);

        // // 2D overlay on swapchain
        // self.render_feature_2d_helper
        //     .draw_2d_features(ledger, &mut self.graphics_mappings, &mut encoder, &output, event_queue);

        // // ── capture step ────────────────────────────────────────
        // // capture AFTER post-processing and 2D — from swapchain, not offscreen
        // let s = services();
        // if let Some(capture_tex) = s.gpu.capture_texture() {
        //     let cap_size = capture_tex.size();
        //     let out_size = output.texture.size();

        //     let copy_width = cap_size.width.min(out_size.width);
        //     let copy_height = cap_size.height.min(out_size.height);

        //     // println!("[render] capture_texture found — copying from swapchain");

        //     encoder.copy_texture_to_texture(
        //         egui_wgpu::wgpu::TexelCopyTextureInfo {
        //             texture: &output.texture, // ← swapchain, not offscreen
        //             mip_level: 0,
        //             origin: egui_wgpu::wgpu::Origin3d::ZERO,
        //             aspect: egui_wgpu::wgpu::TextureAspect::All,
        //         },
        //         egui_wgpu::wgpu::TexelCopyTextureInfo {
        //             texture: capture_tex,
        //             mip_level: 0,
        //             origin: egui_wgpu::wgpu::Origin3d::ZERO,
        //             aspect: egui_wgpu::wgpu::TextureAspect::All,
        //         },
        //         egui_wgpu::wgpu::Extent3d {
        //             width: copy_width,
        //             height: copy_height,
        //             depth_or_array_layers: 1,
        //         },
        //     );
        // }
        // // ────────────────────────────────────────────────────────

        // // finalize — present swapchain
        // Self::finalize_frame(output, encoder);
    }
    // fn raw_event(&mut self, _event: WindowEvent) {
    //     // let s = services().gpu.window;
    //     // let _window = SystemGPU::get_window();
    //     // self.egui_renderer.handle_input(&window, &event);
    // }
    fn set_formation(&mut self, ledger: &mut Vec<Ledger>, game_mode: &Formation) {
        let mut graphics_mapping = vec![];
        for x in &game_mode.seats {
            graphics_mapping.push(x.graphics.clone());
        }

        // the ui record carries its screen's rect, so its real size can be read off the record
        for (screen, mapping) in ledger.iter_mut().zip(graphics_mapping.iter()) {
            screen.write::<SysRecordUi>(|state_ui| state_ui.mapping = mapping.clone());
        }

        self.render_feature_3d_helper
            .set_graphics_mappings(&graphics_mapping);

        self.graphics_mappings = graphics_mapping;
        self.is_dirty = true;
    }
}
// impl SystemComponentGraphics for SystemComponentDefaultGraphics {}
impl SystemComponentDefaultGraphics {
    // static
    pub fn register_feature_driver() {}

    // construction
    pub fn new() -> Box<SystemComponentDefaultGraphics> {
        // generate a texture to pass between RenderDrivers that can be written to
        let target_size = Self::capture_size();
        let (_offscreen_texture, offscreen_view) = Self::generate_render_texture(target_size);
        let scene_depth = Self::generate_depth_texture(target_size);
        let gpu = &Services::get().gpu;
        let gpu_pass_timer = GpuPassTimer::new(gpu.device(), gpu.queue().get_timestamp_period());
        let shadow_system = ShadowSystem::new();
        let render_feature_pp_helper = RenderFeaturePostProcessHelper::new(&offscreen_view, &scene_depth.view, &shadow_system.bind_group_layout, target_size);
        let x = Box::new(SystemComponentDefaultGraphics {
            is_dirty: true,
            graphics_mappings: Vec::new(),
            gpu_pass_timer,
            shadow_system,
            // render_feature_2d_helper: RenderFeature2DHelper::new(),
            render_feature_3d_helper: RenderFeature3DHelper::new(),
            render_feature_pp_helper,
            ui_overlay_pass: UiOverlayPass::new(),
            // offscreen_texture,
            offscreen_view,
            scene_depth,
            target_size,
            upscale: None,
        });

        x
    }

    // frame lifecycle
    // pub fn initialize_frame() -> (SurfaceTexture, CommandEncoder, TextureView) {
    //     // get Surface and Device from the GPU
    //     let s = services();
    //     let surface = s.gpu.surface();
    //     let device = s.gpu.device();

    //     // create the output
    //     let output = surface.get_current_texture().unwrap();
    //     let encoder = device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("Render Encoder") });

    //     // draw all post-process
    //     let output_view = output
    //         .texture
    //         .create_view(&egui_wgpu::wgpu::TextureViewDescriptor::default());

    //     (output, encoder, output_view)
    // }
    // pub fn finalize_frame(output: SurfaceTexture, encoder: CommandEncoder) {
    //     // get queue from the GPU
    //     let s = services();
    //     let queue = s.gpu.queue();

    //     // submit commands for execution
    //     queue.submit(iter::once(encoder.finish()));

    //     // present the completed texture
    //     output.present();
    // }

    // a zero-sized texture is invalid in wgpu, so a 0x0 capture still gets 1x1 targets
    fn capture_size() -> (u32, u32) {
        let gpu = &Services::get().gpu;
        (gpu.capture_width.max(1), gpu.capture_height.max(1))
    }
    // the post-process features bind offscreen_view when built, so they are rebuilt with it
    fn ensure_target_size(&mut self, size: (u32, u32)) {
        let full = size == Self::capture_size();
        if size == self.target_size && full == self.upscale.is_none() {
            return;
        }
        self.upscale = if full { None } else { Some(RenderFeatureUpscale::new(Services::get().gpu.device(), size)) };
        if size == self.target_size {
            return;
        }
        let (_offscreen_texture, offscreen_view) = Self::generate_render_texture(size);
        let scene_depth = Self::generate_depth_texture(size);
        self.render_feature_pp_helper = RenderFeaturePostProcessHelper::new(&offscreen_view, &scene_depth.view, &self.shadow_system.bind_group_layout, size);
        self.offscreen_view = offscreen_view;
        self.scene_depth = scene_depth;
        self.target_size = size;
    }

    // dependency
    fn generate_depth_texture((width, height): (u32, u32)) -> TextureAsset {
        RenderFeature3DHelper::create_depth_texture(Services::get().gpu.device(), width, height)
    }
    pub fn generate_render_texture((width, height): (u32, u32)) -> (egui_wgpu::wgpu::Texture, TextureView) {
        let s = Services::get();
        // let surface_config = s.gpu.config();
        // println!("{:#?}", surface_config);
        let device = s.gpu.device();
        let offscreen_texture = device.create_texture(&egui_wgpu::wgpu::TextureDescriptor {
            label: Some("offscreen color"),
            size: egui_wgpu::wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: egui_wgpu::wgpu::TextureDimension::D2,
            format: curio_core::Gpu::SCENE_COLOR_FORMAT,
            usage: egui_wgpu::wgpu::TextureUsages::RENDER_ATTACHMENT | egui_wgpu::wgpu::TextureUsages::TEXTURE_BINDING | egui_wgpu::wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let offscreen_view = offscreen_texture.create_view(&Default::default());
        (offscreen_texture, offscreen_view)
    }
}

pub trait RenderFeatureDriver {
    fn new(render_texture: &TextureView);
    fn raw_event(_event: WindowEvent) {}
    fn set_graphics_mappings(_graphic_mappings: &[GraphicsMapping]) {}
}
