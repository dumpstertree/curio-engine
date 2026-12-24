// shadow_pass_cutout.wgsl: the sun's shadow of a caster cut out by its picture, as a leaf card's

struct ShadowCamera {
    view_proj: mat4x4<f32>,
};
@group(0) @binding(0)
var<uniform> shadow_camera: ShadowCamera;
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
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VSOut {
    let model = mat4x4<f32>(input.model_matrix_0, input.model_matrix_1, input.model_matrix_2, input.model_matrix_3);
    var out: VSOut;
    out.clip_position = shadow_camera.view_proj * model * vec4<f32>(input.position, 1.0);
    out.clip_position.y = -out.clip_position.y;
    out.uv = input.uv;
    return out;
}

// as lit.wgsl drops a pixel under half see-through, so does its shadow
@fragment
fn fs_main(in: VSOut) {
    if (textureSample(picture, picture_sampler, in.uv).a < 0.5) {
        discard;
    }
}
