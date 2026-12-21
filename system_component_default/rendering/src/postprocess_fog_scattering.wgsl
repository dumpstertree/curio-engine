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
    // 1 prefilters into half the frame, 2 straight into a quarter
    prefilter_step: f32,
    // nonzero: 4 taps onto the frame instead of the 9-tap tent
    fast_upsample: u32,
    _pad0: f32,
};

@group(0) @binding(0) var scatter_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: ScatterUniform;
// composite only: the blurred frame and the scene depth
@group(0) @binding(3) var blur_tex: texture_2d<f32>;
@group(0) @binding(4) var depth_tex: texture_depth_2d;

@fragment
fn fs_prefilter(in: VSOut) -> @location(0) vec4<f32> {
    return vec4<f32>(pyramid_downsample_step(source_tex, scatter_sampler, in.uv, true, params.prefilter_step), 1.0);
}

// explicit level samples, so the blur is read only on the fogged pixels that use it
fn scatter_tap(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(blur_tex, scatter_sampler, uv, 0.0).rgb;
}

// the 3x3 tent `t` apart, as the pyramid upsamples
fn scatter_tent(uv: vec2<f32>, t: vec2<f32>) -> vec3<f32> {
    var sum = scatter_tap(uv) * 4.0;
    sum += (scatter_tap(uv + vec2<f32>(-t.x, 0.0)) + scatter_tap(uv + vec2<f32>(t.x, 0.0)) + scatter_tap(uv + vec2<f32>(0.0, -t.y)) + scatter_tap(uv + vec2<f32>(0.0, t.y))) * 2.0;
    sum += scatter_tap(uv + vec2<f32>(-t.x, -t.y)) + scatter_tap(uv + vec2<f32>(t.x, -t.y)) + scatter_tap(uv + vec2<f32>(-t.x, t.y)) + scatter_tap(uv + vec2<f32>(t.x, t.y));
    return sum / 16.0;
}

// four bilinear taps half a step out on the diagonals: the same 1-2-1 tent weights where uv sits on a texel centre
fn scatter_four(uv: vec2<f32>, t: vec2<f32>) -> vec3<f32> {
    let h = t * 0.5;
    return (scatter_tap(uv + vec2<f32>(-h.x, -h.y)) + scatter_tap(uv + vec2<f32>(h.x, -h.y)) + scatter_tap(uv + vec2<f32>(-h.x, h.y)) + scatter_tap(uv + vec2<f32>(h.x, h.y))) * 0.25;
}

@fragment
fn fs_composite(in: VSOut) -> @location(0) vec4<f32> {
    let scene = textureSample(source_tex, scatter_sampler, in.uv);
    let depth = fog_load_depth(depth_tex, in.uv);
    // the sky (cleared depth) is left sharp, as fog leaves it clear
    if (depth >= 1.0) {
        return scene;
    }
    let distance = fog_linear_depth(depth, params.near, params.far);
    let amount = clamp(fog_ramp(distance, params.fog_start, params.fog_end) * fog_ramp(distance, params.fade_start, params.fade_end) * params.intensity, 0.0, 1.0);
    // unfogged pixels stay exactly as they were, without reading the blur
    if (amount <= 0.0) {
        return scene;
    }
    let t = params.scale / vec2<f32>(textureDimensions(blur_tex));
    var blur: vec3<f32>;
    if (params.fast_upsample != 0u) {
        blur = scatter_four(in.uv, t);
    } else {
        blur = scatter_tent(in.uv, t);
    }
    return vec4<f32>(mix(scene.rgb, blur * params.norm * params.tint.rgb, amount), scene.a);
}
