#[cfg(test)]
mod tests {
    use curio_engine::surface_blit::{SurfaceBlit, GAME_FORMAT};
    use egui_wgpu::wgpu::{
        Backends, BufferDescriptor, BufferUsages, Color, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, LoadOp, Maintain, MapMode, Operations, Origin3d, PowerPreference, Queue, RenderPassColorAttachment,
        RenderPassDescriptor, RequestAdapterOptions, StoreOp, TexelCopyBufferInfo, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    };
    use pollster::FutureExt;

    const SIZE: u32 = 64;

    // None when the machine has no adapter at all
    fn device() -> Option<(Device, Queue)> {
        let instance = Instance::new(&InstanceDescriptor { backends: Backends::all(), ..Default::default() });
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .block_on()?;
        adapter
            .request_device(
                &DeviceDescriptor {
                    label: Some("surface blit test"),
                    required_features: Features::empty(),
                    required_limits: Limits::default(),
                    memory_hints: Default::default(),
                },
                None,
            )
            .block_on()
            .ok()
    }

    // the game frame cleared to red, blitted onto a bgra target the way a Linux swapchain usually is
    #[test]
    fn a_game_frame_reaches_a_bgra_swapchain_in_its_own_colours() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the surface blit test is skipped");
            return;
        };
        let surface_format = TextureFormat::Bgra8UnormSrgb;
        let blit = SurfaceBlit::new(&device, surface_format, SIZE, SIZE);
        assert_eq!(blit.texture.format(), GAME_FORMAT);

        let swapchain = device.create_texture(&TextureDescriptor {
            label: Some("swapchain stand-in"),
            size: Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: surface_format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let swapchain_view = swapchain.create_view(&TextureViewDescriptor::default());
        let readback = device.create_buffer(&BufferDescriptor {
            label: Some("readback"),
            size: (SIZE * SIZE * 4) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        device.push_error_scope(ErrorFilter::Validation);
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("surface blit test") });
        encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("game frame"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &blit.view,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(Color::RED), store: StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        blit.draw(&mut encoder, &swapchain_view);
        encoder.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                texture: &swapchain,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            TexelCopyBufferInfo {
                buffer: &readback,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: Some(SIZE),
                },
            },
            Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        );
        queue.submit(std::iter::once(encoder.finish()));
        assert_eq!(device.pop_error_scope().block_on().map(|e| e.to_string()), None, "the blit failed validation");

        readback.slice(..).map_async(MapMode::Read, |_| {});
        device.poll(Maintain::Wait);
        let pixels = readback.slice(..).get_mapped_range().to_vec();
        // bgra byte order: red lands in the third byte; corners and centre all covered by the triangle
        for (x, y) in [(0, 0), (SIZE - 1, 0), (0, SIZE - 1), (SIZE - 1, SIZE - 1), (SIZE / 2, SIZE / 2)] {
            let i = ((y * SIZE + x) * 4) as usize;
            assert_eq!(&pixels[i..i + 4], &[0, 0, 255, 255], "pixel ({}, {}) is not red", x, y);
        }
    }
}
