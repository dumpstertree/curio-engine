// Fog scattering: the frame blurred through the blur pyramid, then each pixel mixed toward the blur by its fog amount.
// postprocess_blur_pyramid_common.wgsl and postprocess_fog_common.wgsl are prepended.

struct ScatterUniform {
    tint: vec4<f32>,
    fog_start: f32,
    fog_end: f32,
    near: f32,
    far: f32,
    fade_start: f32,
    fade_end: f32,
    intensity: f32,
    // the pyramid's upsample step, so the last upsample onto the frame matches the others
    scale: f32,
    // 1 / what the pyramid summed, to keep the frame's brightness
    norm: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0) var scatter_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: ScatterUniform;
// composite only: the blurred frame and the scene depth
@group(0) @binding(3) var blur_tex: texture_2d<f32>;
@group(0) @binding(4) var depth_tex: texture_depth_2d;

@fragment
fn fs_prefilter(in: VSOut) -> @location(0) vec4<f32> {
    return vec4<f32>(pyramid_downsample(source_tex, scatter_sampler, in.uv, true), 1.0);
}

@fragment
fn fs_composite(in: VSOut) -> @location(0) vec4<f32> {
    let scene = textureSample(source_tex, scatter_sampler, in.uv);
    // sampled before any branch: textureSample needs uniform control flow
    let blur = pyramid_upsample(blur_tex, scatter_sampler, in.uv, params.scale) * params.norm * params.tint.rgb;
    let depth = fog_load_depth(depth_tex, in.uv);
    let distance = fog_linear_depth(depth, params.near, params.far);
    let amount = clamp(fog_ramp(distance, params.fog_start, params.fog_end) * fog_ramp(distance, params.fade_start, params.fade_end) * params.intensity, 0.0, 1.0);
    // the sky (cleared depth) is left sharp, as fog leaves it clear; unfogged pixels stay exactly as they were
    let keep = depth >= 1.0 || amount <= 0.0;
    return select(vec4<f32>(mix(scene.rgb, blur, amount), scene.a), scene, keep);
}
