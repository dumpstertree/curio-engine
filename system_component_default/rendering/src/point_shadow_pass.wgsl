// point_shadow_pass.wgsl: one cube face of a point light's shadow, storing distance to the light / radius as depth.

struct PointShadowFace {
    view_proj: mat4x4<f32>,
    // xyz = light position, w = radius
    light: vec4<f32>,
};
@group(0) @binding(0)
var<uniform> face: PointShadowFace;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(5) model_matrix_0: vec4<f32>,
    @location(6) model_matrix_1: vec4<f32>,
    @location(7) model_matrix_2: vec4<f32>,
    @location(8) model_matrix_3: vec4<f32>,
};

struct VSOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VSOut {
    let model = mat4x4<f32>(
        input.model_matrix_0,
        input.model_matrix_1,
        input.model_matrix_2,
        input.model_matrix_3,
    );
    let world = model * vec4<f32>(input.position, 1.0);
    var out: VSOut;
    out.clip_position = face.view_proj * world;
    out.world_pos = world.xyz;
    return out;
}

@fragment
fn fs_main(in: VSOut) -> @builtin(frag_depth) f32 {
    return clamp(length(in.world_pos - face.light.xyz) / face.light.w, 0.0, 1.0);
}
