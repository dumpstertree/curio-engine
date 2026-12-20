#[cfg(test)]
mod tests {
    use egui_wgpu::wgpu::{
        util::{BufferInitDescriptor, DeviceExt},
        Backends, BindGroupDescriptor, BindGroupEntry, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, ComputePassDescriptor, ComputePipelineDescriptor, Device, DeviceDescriptor, ErrorFilter, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, PowerPreference, Queue,
        RequestAdapterOptions, ShaderModuleDescriptor, ShaderSource,
    };
    use pollster::FutureExt;
    use std::convert::TryInto;

    const LIT: &str = include_str!("../../../assets/built_in/shader_module/lit.wgsl");

    // Runs the lit shader's lighting for one surface point with the sun shadow off (out[0]) and full (out[1]).
    const PROBE: &str = "
@group(0) @binding(7)
var<storage, read_write> probe_out: array<vec4<f32>, 2>;

@compute @workgroup_size(1)
fn probe_main() {
    let N = vec3<f32>(0.0, 0.0, 1.0);
    let V = vec3<f32>(0.0, 0.0, 1.0);
    let P = vec3<f32>(0.0, 0.0, 0.0);
    probe_out[0] = vec4<f32>(compute_forward_lighting(N, V, P, 1.0), 0.0);
    probe_out[1] = vec4<f32>(compute_forward_lighting(N, V, P, 0.0), 0.0);
}
";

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
                    label: Some("lit shader test"),
                    required_features: Features::empty(),
                    required_limits: Limits::default(),
                    memory_hints: Default::default(),
                },
                None,
            )
            .block_on()
            .ok()
    }

    // One light laid out like the shader's LightBuffer: count, then 16 lights of position, color_intensity, direction_radius.
    fn light_buffer(position: [f32; 4], direction_radius: [f32; 4]) -> Vec<u8> {
        let mut floats = vec![0.0f32; 4 + 16 * 12];
        floats[4..8].copy_from_slice(&position);
        floats[8..12].copy_from_slice(&[1.0, 1.0, 1.0, 1.0]);
        floats[12..16].copy_from_slice(&direction_radius);
        let mut bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        bytes[0..4].copy_from_slice(&1u32.to_le_bytes());
        bytes
    }

    // [unshadowed, shadowed] red channel of the light reaching the probe point
    fn probe(device: &Device, queue: &Queue, lights: &[u8]) -> [f32; 2] {
        device.push_error_scope(ErrorFilter::Validation);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("lit probe"),
            source: ShaderSource::Wgsl(format!("{}\n{}", LIT, PROBE).into()),
        });
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("lit probe"),
            layout: None,
            module: &module,
            entry_point: Some("probe_main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let light_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("lights"),
            contents: lights,
            usage: BufferUsages::STORAGE,
        });
        let out = device.create_buffer(&BufferDescriptor {
            label: Some("probe out"),
            size: 32,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&BufferDescriptor {
            label: Some("readback"),
            size: 32,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let out_group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry { binding: 7, resource: out.as_entire_binding() }],
        });
        // group 1 holds only the camera, which the probe does not read
        let empty_group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(1),
            entries: &[],
        });
        let light_group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(2),
            entries: &[BindGroupEntry { binding: 0, resource: light_buffer.as_entire_binding() }],
        });

        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("lit probe") });
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor { label: None, timestamp_writes: None });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &out_group, &[]);
            pass.set_bind_group(1, &empty_group, &[]);
            pass.set_bind_group(2, &light_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&out, 0, &readback, 0, 32);
        queue.submit(Some(encoder.finish()));
        if let Some(error) = device.pop_error_scope().block_on() {
            panic!("lit probe failed validation: {}", error);
        }

        readback.slice(..).map_async(MapMode::Read, |_| {});
        device.poll(Maintain::Wait);
        let data = readback.slice(..).get_mapped_range();
        let read = |offset: usize| f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
        [read(0), read(16)]
    }

    #[test]
    fn the_suns_shadow_does_not_dim_a_point_light() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the lit shader test is skipped");
            return;
        };
        // point light 2 units in front of the surface, radius 6
        let [lit, shadowed] = probe(&device, &queue, &light_buffer([0.0, 0.0, 2.0, 1.0], [0.0, 0.0, 0.0, 6.0]));
        assert!(lit > 0.2, "the point light should reach the surface, got {}", lit);
        assert_eq!(lit, shadowed);
    }

    #[test]
    fn the_suns_shadow_still_dims_the_sun() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the lit shader test is skipped");
            return;
        };
        // sun shining straight onto the surface
        let [lit, shadowed] = probe(&device, &queue, &light_buffer([0.0, 0.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0]));
        assert!(shadowed < lit, "the sun should be dimmed in its own shadow: lit {}, shadowed {}", lit, shadowed);
    }
}
