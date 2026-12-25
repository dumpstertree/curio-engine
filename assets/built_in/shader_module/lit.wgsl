// Joined after lit_common.wgsl.
// ----------------- Vertex Output -----------------
struct VSOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) world_pos: vec3<f32>,
    @location(3) shadow_pos: vec4<f32>,
    @location(4) tint: vec4<f32>,
}

// ----------------- Vertex Shader -----------------
@vertex
fn vs_main(model: VertexInput, instance: InstanceInput) -> VSOut {
    let model_matrix = mat4x4<f32>(
        instance.model_matrix_0,
        instance.model_matrix_1,
        instance.model_matrix_2,
        instance.model_matrix_3,
    );

    let world_position = model_matrix * vec4<f32>(model.position, 1.0);
    let normal_matrix = mat3x3<f32>(
        model_matrix[0].xyz,
        model_matrix[1].xyz,
        model_matrix[2].xyz
    );

    var out: VSOut;
    out.clip_position = camera.view_proj * vec4<f32>(curve_world(world_position.xyz), 1.0);
    out.tex_coords = model.uv0;
    out.world_pos = world_position.xyz;
    out.normal = normalize(normal_matrix * model.normal);
    out.tint = instance.tint;

    // transform vertex into light clip space
    out.shadow_pos = shadow_camera.light_view_proj * world_position;

    return out;
}

// ----------------- Fragment Shader -----------------
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    let tex_sample = textureSample(t_diffuse, s_diffuse, in.tex_coords);
    if (tex_sample.a < 0.5) {
        discard;
    }

    let albedo = tex_sample.rgb;
    let N = normalize(in.normal);
    let V = normalize(camera.view_pos.xyz - in.world_pos);

    let shadow_factor = compute_shadow_factor(in.shadow_pos);
    var point_shadows: array<f32, 16>;
    for (var i = 0u; i < 16u; i = i + 1u) {
        point_shadows[i] = 1.0;
        let light = light_buffer.lights[i];
        if (i < light_buffer.count && u32(light.position.w) == 1u && light.params.y >= 0.0 && length(light.position.xyz - in.world_pos) < light.direction_radius.w) {
            point_shadows[i] = compute_point_shadow(light, in.world_pos, N);
        }
    }
    let light_color = compute_forward_lighting_shadowed(N, V, in.world_pos, shadow_factor, point_shadows);

    let tint = tint_data.color * in.tint;
    let tinted_color = albedo * tint.rgb;
    return vec4<f32>(tinted_color * light_color, tex_sample.a * tint.a);
}
