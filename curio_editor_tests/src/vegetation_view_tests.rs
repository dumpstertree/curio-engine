//! The editor's 3D view draws vegetation with the engine's own shader (f-nfsv).
#[cfg(test)]
mod tests {
    use crate::scene::{DrawnScene, SceneRenderer};
    use curio_editor_api::{Drawing, DrawnMesh, DrawnVegetation, MeshData, Vertex};
    use egui_wgpu::wgpu;
    use egui_wgpu::RenderState;
    use glam::{Mat4, Vec3};
    use std::sync::Arc;

    const SIZE: u32 = 64;

    // None when the machine has no adapter at all
    fn gpu() -> Option<RenderState> {
        let instance = wgpu::Instance::new(&Default::default());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default(), None)).ok()?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let renderer = egui_wgpu::Renderer::new(&device, format, None, 1, false);
        Some(RenderState {
            available_adapters: vec![],
            adapter,
            target_format: format,
            renderer: Arc::new(egui::mutex::RwLock::new(renderer)),
            device,
            queue,
        })
    }

    // the view's frame as egui shows it
    fn shown(gpu: &RenderState, id: egui::TextureId) -> Vec<u8> {
        let size = wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 };
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: gpu.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let context = egui::Context::default();
        let all = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(SIZE as f32));
        let input = egui::RawInput { screen_rect: Some(all), ..Default::default() };
        let output = context.run(input, |context| {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            context
                .layer_painter(egui::LayerId::background())
                .image(id, all, uv, egui::Color32::WHITE);
        });
        let shapes = context.tessellate(output.shapes, 1.0);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [SIZE, SIZE], pixels_per_point: 1.0 };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut renderer = gpu.renderer.write();
        for (id, delta) in &output.textures_delta.set {
            renderer.update_texture(&gpu.device, &gpu.queue, *id, delta);
        }
        renderer.update_buffers(&gpu.device, &gpu.queue, &mut encoder, &shapes, &screen);
        {
            let view = target.create_view(&Default::default());
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: Default::default(),
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            renderer.render(&mut pass, &shapes, &screen);
        }
        let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (SIZE * SIZE * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIZE * 4),
            rows_per_image: None,
        };
        encoder.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &readback, layout }, size);
        gpu.queue.submit([encoder.finish()]);
        readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        gpu.device.poll(wgpu::Maintain::Wait);
        readback.slice(..).get_mapped_range().to_vec()
    }

    // a sheet two metres across facing +z, whose top leans in the wind, with light through it as far as `through`
    fn leaf(through: f32) -> DrawnMesh {
        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        let vertices = corners.map(|p: [f32; 2]| Vertex {
            position: [p[0], p[1], 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.5; 2],
        });
        let layer = [[1.0, 1.0, 1.0, through], [0.0; 4], [1.0, 1.0, 0.0, 0.0], [0.0; 4]];
        DrawnMesh {
            object: 0,
            mesh: Arc::new(MeshData {
                vertices: vertices.to_vec(),
                indices: vec![0, 1, 2, 0, 2, 3],
            }),
            matrix: Mat4::IDENTITY.to_cols_array_2d(),
            tint: [0.2, 0.4, 0.2, 1.0],
            texture: None,
            lit: true,
            vegetation: Some(Arc::new(DrawnVegetation {
                weights: corners
                    .map(|p| [p[1].max(0.0), 0.0, 0.0, -1.0, 0.0, 0.0])
                    .to_vec(),
                layers: vec![layer; 32],
            })),
        }
    }

    #[test]
    fn a_view_shows_leaves_as_the_game_does() {
        let Some(gpu) = gpu() else {
            println!("no gpu adapter: the vegetation view test is skipped");
            return;
        };
        let mut renderer = SceneRenderer::new(gpu.clone());
        let mut frame = |mesh: &DrawnMesh, behind: bool, wind: f32| {
            let eye = Vec3::new(0.0, 0.0, if behind { -3.0 } else { 3.0 });
            let view_proj = Mat4::perspective_rh(1.0, 1.0, 0.1, 50.0) * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
            // the light is always on the +z side
            renderer.set_light(Some(([0.0, 0.0, 1.0], [1.0; 3])));
            renderer.set_wind([[1.0, 0.0, wind, 0.0], [0.0, 0.0, 0.1, 0.0]]);
            gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let scene = DrawnScene::from_drawing(&Drawing { meshes: vec![mesh.clone()], moving: false });
            let id = renderer.draw(&scene, view_proj, SIZE, SIZE, egui::Color32::BLACK);
            let pixels = shown(&gpu, id);
            let error = pollster::block_on(gpu.device.pop_error_scope());
            assert!(error.is_none(), "{error:?}");
            pixels
        };
        let middle = |pixels: &[u8]| pixels[((SIZE * SIZE / 2 + SIZE / 2) * 4 + 1) as usize];
        let (thin, thick) = (leaf(1.0), leaf(0.0));
        let front = middle(&frame(&thick, false, 0.0));
        let (glows, dark) = (middle(&frame(&thin, true, 0.0)), middle(&frame(&thick, true, 0.0)));
        assert!(front > 100 && dark > 50, "one of its faces is not drawn: {front} and {dark}");
        assert!(glows > dark + 30, "against the light {glows} is no brighter than {dark}");
        assert!(frame(&thin, false, 0.0) != frame(&thin, false, 1.0), "it stands still in a wind");
        // in plain colours both of its faces show too
        let plain = DrawnMesh { lit: false, ..thin.clone() };
        assert_eq!(middle(&frame(&plain, false, 0.0)), middle(&frame(&plain, true, 0.0)));
        assert!(middle(&frame(&plain, true, 0.0)) > 100);
    }
}
