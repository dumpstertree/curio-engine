// point_shadow_pass_cutout.wgsl: point_shadow_pass.wgsl for a caster cut out by its picture, as a leaf card

struct PointShadowFace {
    view_proj: mat4x4<f32>,
    // xyz = light position, w = radius
    light: vec4<f32>,
};
@group(0) @binding(0)
var<uniform> face: PointShadowFace;
@group(1) @binding(0)
var picture: texture_2d<f32>;
@group(1) @binding(1)
var picture_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(5) model_matrix_0: vec4<f32>,
    @location(6) model_matrix_1: vec4<f32>,
    @location(7) model_matrix_2: vec4<f32>,
    @location(8) model_matrix_3: vec4<f32>,
};

struct VSOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VSOut {
    let model = mat4x4<f32>(input.model_matrix_0, input.model_matrix_1, input.model_matrix_2, input.model_matrix_3);
    let world = model * vec4<f32>(input.position, 1.0);
    var out: VSOut;
    out.clip_position = face.view_proj * world;
    out.world_pos = world.xyz;
    out.uv = input.uv;
    return out;
}

@fragment
fn fs_main(in: VSOut) -> @builtin(frag_depth) f32 {
    if (textureSample(picture, picture_sampler, in.uv).a < 0.5) {
        discard;
    }
    return clamp(length(in.world_pos - face.light.xyz) / face.light.w, 0.0, 1.0);
}
