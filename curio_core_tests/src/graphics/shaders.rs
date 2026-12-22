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

    // the default ambient: white at strength 0.1
    const DEFAULT_AMBIENT: [f32; 4] = [1.0, 1.0, 1.0, 0.1];

    // One light laid out like the shader's LightBuffer: count, then 16 lights of position, color_intensity, direction_radius, params, then the ambient.
    fn light_buffer(position: [f32; 4], direction_radius: [f32; 4]) -> Vec<u8> {
        light_buffer_with_falloff(position, direction_radius, 1.0)
    }
    fn light_buffer_with_falloff(position: [f32; 4], direction_radius: [f32; 4], falloff: f32) -> Vec<u8> {
        build_light_buffer(1, position, direction_radius, falloff, DEFAULT_AMBIENT)
    }
    fn build_light_buffer(count: u32, position: [f32; 4], direction_radius: [f32; 4], falloff: f32, ambient: [f32; 4]) -> Vec<u8> {
        let mut floats = vec![0.0f32; 4 + 16 * 16 + 4];
        floats[4..8].copy_from_slice(&position);
        floats[8..12].copy_from_slice(&[1.0, 1.0, 1.0, 1.0]);
        floats[12..16].copy_from_slice(&direction_radius);
        floats[16] = falloff;
        floats[4 + 16 * 16..].copy_from_slice(&ambient);
        let mut bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        bytes[0..4].copy_from_slice(&count.to_le_bytes());
        bytes
    }

    // [unshadowed, shadowed] red channel of the light reaching the probe point
    fn probe(device: &Device, queue: &Queue, lights: &[u8]) -> [f32; 2] {
        let out = probe_raw(device, queue, lights);
        [out[0], out[4]]
    }

    // both probe results, unshadowed then shadowed, as rgba
    fn probe_raw(device: &Device, queue: &Queue, lights: &[u8]) -> [f32; 8] {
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
        std::array::from_fn(|i| f32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap()))
    }

    // the probe's rgb with the sun shadow off
    fn probe_rgb(device: &Device, queue: &Queue, lights: &[u8]) -> [f32; 3] {
        let out = probe_raw(device, queue, lights);
        [out[0], out[1], out[2]]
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

    #[test]
    fn a_surface_with_no_lights_takes_the_ambient_colour_times_its_strength() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the lit shader test is skipped");
            return;
        };
        let dark = build_light_buffer(0, [0.0; 4], [0.0; 4], 1.0, [0.2, 0.4, 0.8, 0.5]);
        let rgb = probe_rgb(&device, &queue, &dark);
        for (got, want) in rgb.iter().zip([0.1, 0.2, 0.4]) {
            assert!((got - want).abs() < 1e-6, "the unlit surface should be the ambient colour times its strength, got {:?}", rgb);
        }
        let default = probe_rgb(&device, &queue, &build_light_buffer(0, [0.0; 4], [0.0; 4], 1.0, DEFAULT_AMBIENT));
        assert_eq!(default, [0.1, 0.1, 0.1], "the default ambient should be the old white 0.1");
    }

    const AMBIENT: f32 = 0.1;

    // point light light this far straight in front of the probe surface, minus ambient
    fn point_at(device: &Device, queue: &Queue, dist: f32, radius: f32, falloff: f32) -> f32 {
        probe(device, queue, &light_buffer_with_falloff([0.0, 0.0, dist, 1.0], [0.0, 0.0, 0.0, radius], falloff))[0] - AMBIENT
    }

    // the curve before the radius window: diffuse 1 plus specular 0.3, over the old distance term
    fn unwindowed(dist: f32) -> f32 {
        1.3 / (1.0 + 0.09 * dist + 0.032 * dist * dist)
    }

    #[test]
    fn a_point_light_fades_to_zero_at_its_radius() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the lit shader test is skipped");
            return;
        };
        let radius = 9.0;
        let at = point_at(&device, &queue, radius, radius, 1.0);
        let outside = point_at(&device, &queue, radius + 0.05, radius, 1.0);
        let just_inside = point_at(&device, &queue, radius - 0.05, radius, 1.0);
        let inside = point_at(&device, &queue, radius - 0.5, radius, 1.0);
        assert!(at.abs() < 1e-6, "the light at its radius should be 0, got {}", at);
        assert!(outside.abs() < 1e-6, "the light past its radius should be 0, got {}", outside);
        assert!(just_inside > 0.0, "the light just inside its radius should still reach, got {}", just_inside);
        // zero slope at the edge: 0.05 in from the radius keeps well under 1% of the old cutoff value (about 0.33 here)
        assert!(just_inside < 0.01 * unwindowed(radius), "the light should ease out, not step, near its radius: {} at 0.05 inside", just_inside);
        assert!(inside > just_inside, "the light should fall off toward its radius: {} at 0.5 inside, {} at 0.05 inside", inside, just_inside);
    }

    #[test]
    fn a_point_light_keeps_its_old_brightness_within_half_its_radius() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the lit shader test is skipped");
            return;
        };
        let radius = 9.0;
        for dist in [0.5, 1.5, 3.0, 4.5] {
            let lit = point_at(&device, &queue, dist, radius, 1.0);
            let old = unwindowed(dist);
            assert!((lit - old).abs() <= 0.02 * old, "at {} the light should stay within 2% of {}, got {}", dist, old, lit);
        }
    }

    #[test]
    fn a_higher_falloff_makes_a_tighter_pool() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the lit shader test is skipped");
            return;
        };
        let radius = 9.0;
        let broad = point_at(&device, &queue, 3.0, radius, 0.0);
        let normal = point_at(&device, &queue, 3.0, radius, 1.0);
        let tight = point_at(&device, &queue, 3.0, radius, 3.0);
        assert!(broad > normal && normal > tight, "falloff 0, 1 and 3 should dim in order at the same distance: {} {} {}", broad, normal, tight);
        // a falloff of 0 is only the radius window, so it stays near full strength inside it
        assert!((broad - 1.3).abs() < 0.02, "falloff 0 should barely dim at a third of the radius, got {}", broad);
        assert!(point_at(&device, &queue, radius, radius, 0.0).abs() < 1e-6, "falloff 0 should still end at the radius");
    }
}
