struct Camera {
    view_proj: mat4x4<f32>,
}
@group(0) @binding(0)
var<uniform> camera: Camera;

@group(1) @binding(0)
var picture: texture_2d<f32>;
@group(1) @binding(1)
var picture_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) matrix_0: vec4<f32>,
    @location(4) matrix_1: vec4<f32>,
    @location(5) matrix_2: vec4<f32>,
    @location(6) matrix_3: vec4<f32>,
    @location(7) tint: vec4<f32>,
    // x: 1 when lit
    @location(8) options: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) tint: vec4<f32>,
    @location(3) @interpolate(flat) lit: f32,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let matrix = mat4x4<f32>(in.matrix_0, in.matrix_1, in.matrix_2, in.matrix_3);
    var out: VertexOutput;
    out.position = camera.view_proj * matrix * vec4<f32>(in.position, 1.0);
    out.normal = (matrix * vec4<f32>(in.normal, 0.0)).xyz;
    out.uv = in.uv;
    out.tint = in.tint;
    out.lit = in.options.x;
    return out;
}

// one lamp over the shoulder and a soft fill from the sky, so every side of a model can be told apart
const TO_LIGHT: vec3<f32> = vec3<f32>(0.39, 0.78, 0.49);

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(picture, picture_sampler, in.uv);
    // as in the engine's shaders
    if (color.a < 0.5) {
        discard;
    }
    var light = 1.0;
    if (in.lit > 0.5 && dot(in.normal, in.normal) > 0.0) {
        let normal = normalize(in.normal);
        light = 0.45 + 0.15 * normal.y + 0.65 * max(dot(normal, TO_LIGHT), 0.0);
    }
    return vec4<f32>(color.rgb * in.tint.rgb * light, 1.0);
}
