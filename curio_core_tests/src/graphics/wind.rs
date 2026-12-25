#[cfg(test)]
mod tests {
    use curio_core::Shaders;
    use egui_wgpu::wgpu::{
        util::{BufferInitDescriptor, DeviceExt},
        Backends, BindGroupDescriptor, BindGroupEntry, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, ComputePassDescriptor, ComputePipelineDescriptor, Device, DeviceDescriptor, ErrorFilter, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, PowerPreference, Queue,
        RequestAdapterOptions, ShaderModuleDescriptor, ShaderSource,
    };
    use pollster::FutureExt;

    // sways each place that is given, rooted at the origin: xyz, and w how far along its blade it is
    const PROBE: &str = "
@group(0) @binding(7)
var<storage, read_write> places: array<vec4<f32>>;

@compute @workgroup_size(1)
fn probe_main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = places[id.x];
    let s = Sway(p.w, 0.0, 0.0, 0.3, vec3<f32>(0.0), 0.0, 1.0);
    places[id.x] = vec4<f32>(sway(p.xyz, vec3<f32>(0.0, 1.0, 0.0), s).position, p.w);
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
                    label: Some("wind test"),
                    required_features: Features::empty(),
                    required_limits: Limits::default(),
                    memory_hints: Default::default(),
                },
                None,
            )
            .block_on()
            .ok()
    }

    fn bytes(numbers: &[f32]) -> Vec<u8> {
        numbers.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    // `places` as a steady wind of `strength` toward `way` moves them
    fn swayed(device: &Device, queue: &Queue, places: &[[f32; 4]], way: [f32; 2], strength: f32) -> Vec<[f32; 4]> {
        device.push_error_scope(ErrorFilter::Validation);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("wind probe"),
            source: ShaderSource::Wgsl(format!("{}\n{}", Shaders::vegetation_source(), PROBE).into()),
        });
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("wind probe"),
            layout: None,
            module: &module,
            entry_point: Some("probe_main"),
            compilation_options: Default::default(),
            cache: None,
        });
        // the camera's eye, view and curvature, then its wind and gusts
        let mut camera = vec![0.0; 24];
        camera.extend([way[0], way[1], strength, 0.7, 0.0, 0.0, 0.1, 0.0]);
        let camera = device.create_buffer_init(&BufferInitDescriptor {
            label: None,
            contents: &bytes(&camera),
            usage: BufferUsages::UNIFORM,
        });
        let size = (places.len() * 16) as u64;
        let out = device.create_buffer_init(&BufferInitDescriptor {
            label: None,
            contents: &bytes(&places.concat()),
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
        });
        let readback = device.create_buffer(&BufferDescriptor {
            label: None,
            size,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let group = |index, binding, buffer: &egui_wgpu::wgpu::Buffer| {
            device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(index),
                entries: &[BindGroupEntry { binding, resource: buffer.as_entire_binding() }],
            })
        };
        let (places_group, camera_group) = (group(0, 7, &out), group(1, 0, &camera));
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor { label: None, timestamp_writes: None });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &places_group, &[]);
            pass.set_bind_group(1, &camera_group, &[]);
            pass.dispatch_workgroups(places.len() as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&out, 0, &readback, 0, size);
        queue.submit(Some(encoder.finish()));
        if let Some(error) = device.pop_error_scope().block_on() {
            panic!("the wind probe failed validation: {}", error);
        }
        readback.slice(..).map_async(MapMode::Read, |_| {});
        device.poll(Maintain::Wait);
        let data = readback.slice(..).get_mapped_range();
        let numbers: Vec<f32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|x| f32::from_le_bytes(*x))
            .collect();
        numbers.as_chunks::<4>().0.to_vec()
    }

    // a blade a metre long that turns by `over` radians toward +x on its way up
    fn blade(over: f32) -> Vec<[f32; 4]> {
        const PIECES: usize = 60;
        let mut p = [0.0f32; 2];
        let mut out = vec![[0.0; 4]];
        for k in 0..PIECES {
            let (s, c) = (over * (k as f32 + 0.5) / PIECES as f32).sin_cos();
            p = [p[0] + s / PIECES as f32, p[1] + c / PIECES as f32];
            out.push([p[0], p[1], 0.0, (k + 1) as f32 / PIECES as f32]);
        }
        out
    }

    fn length(places: &[[f32; 4]]) -> f32 {
        places
            .windows(2)
            .map(|x| {
                (0..3)
                    .map(|i| (x[1][i] - x[0][i]).powi(2))
                    .sum::<f32>()
                    .sqrt()
            })
            .sum()
    }

    #[test]
    fn a_blade_bends_in_an_arc_and_keeps_its_length() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the wind test is skipped");
            return;
        };
        for over in [0.0, 0.4, 0.8, 1.2] {
            let still = blade(over);
            // with its own bend, against it, across it and slantwise
            for way in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.6, 0.8]] {
                for strength in [0.1, 0.4, 1.0, 5.0] {
                    let bent = swayed(&device, &queue, &still, way, strength);
                    let ratio = length(&bent) / length(&still);
                    assert!((ratio - 1.0).abs() < 0.05, "a blade bent by {} is {} of its length in a wind of {} toward {:?}", over, ratio, strength, way);
                    assert!(bent[0][..3].iter().all(|x| x.abs() < 1e-6), "its root moved to {:?}", bent[0]);
                    let (tip, was) = (bent.last().unwrap(), still.last().unwrap());
                    let gone = (tip[0] - was[0]) * way[0] + (tip[2] - was[2]) * way[1];
                    assert!(gone > 0.03 * strength.min(1.0), "it went {} with the wind", gone);
                }
            }
        }
    }

    #[test]
    fn without_a_wind_or_a_weight_nothing_moves() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the wind test is skipped");
            return;
        };
        let still = blade(0.6);
        assert_eq!(swayed(&device, &queue, &still, [1.0, 0.0], 0.0), still);
        let unweighted: Vec<[f32; 4]> = still.iter().map(|p| [p[0], p[1], p[2], 0.0]).collect();
        assert_eq!(swayed(&device, &queue, &unweighted, [1.0, 0.0], 1.0), unweighted);
    }
}
