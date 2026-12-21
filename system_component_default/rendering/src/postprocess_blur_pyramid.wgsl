// The blur pyramid's own passes; postprocess_blur_pyramid_common.wgsl is prepended.

struct PyramidUniform {
    scale: f32,
    // each coarser level's share against the finer one it is added to
    weight: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var pyramid_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: PyramidUniform;

@fragment
fn fs_down(in: VSOut) -> @location(0) vec4<f32> {
    return vec4<f32>(pyramid_downsample(source_tex, pyramid_sampler, in.uv, false), 1.0);
}

// blended additively over the larger level, so each level on the way up carries every smaller one
@fragment
fn fs_up(in: VSOut) -> @location(0) vec4<f32> {
    return vec4<f32>(pyramid_upsample(source_tex, pyramid_sampler, in.uv, params.scale) * params.weight, 0.0);
}
