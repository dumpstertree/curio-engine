// Bloom: the bright light prefiltered into the blur pyramid's first level, then the blurred glow added over the frame.
// postprocess_blur_pyramid_common.wgsl is prepended.

struct BloomUniform {
    threshold: f32,
    knee: f32,
    intensity: f32,
    // the pyramid's upsample step, so the last upsample onto the frame matches the others
    scale: f32,
};

@group(0) @binding(0) var bloom_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: BloomUniform;
// composite only: the blurred glow
@group(0) @binding(3) var glow_tex: texture_2d<f32>;

@fragment
fn fs_prefilter(in: VSOut) -> @location(0) vec4<f32> {
    let color = pyramid_downsample(source_tex, bloom_sampler, in.uv, true);
    let luma = pyramid_luma(color);
    // the light above the threshold glows, eased in by a quadratic knee; keeps the hue
    let knee = max(params.threshold * params.knee, 0.0001);
    let soft = clamp(luma - params.threshold + knee, 0.0, 2.0 * knee);
    let above = max(soft * soft / (4.0 * knee), luma - params.threshold);
    return vec4<f32>(color * (above / max(luma, 0.0001)), 1.0);
}

@fragment
fn fs_composite(in: VSOut) -> @location(0) vec4<f32> {
    let scene = textureSample(source_tex, bloom_sampler, in.uv);
    let glow = pyramid_upsample(glow_tex, bloom_sampler, in.uv, params.scale);
    return vec4<f32>(scene.rgb + glow * params.intensity, scene.a);
}
