// Bloom: bright pass into a half-size target, a separable gaussian blur, then the glow added over the frame.

struct BloomUniform {
    threshold: f32,
    intensity: f32,
    radius: f32,
    _pad: f32,
    // one texel of the half-size targets, in uv
    texel: vec2<f32>,
    _pad2: vec2<f32>,
};

@group(0) @binding(0) var bloom_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: BloomUniform;
// composite only: the blurred glow
@group(0) @binding(3) var glow_tex: texture_2d<f32>;

struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> VSOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    var out: VSOut;
    out.pos = vec4<f32>(pos[i], 0.0, 1.0);
    out.uv = (out.pos.xy + vec2<f32>(1.0, 1.0)) * 0.5;
    out.uv.y = 1.0 - out.uv.y;
    return out;
}

@fragment
fn fs_bright(in: VSOut) -> @location(0) vec4<f32> {
    let color = textureSample(source_tex, bloom_sampler, in.uv).rgb;
    let luma = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    // the frame is 8-bit, so the glow ramps from the threshold to full at white, keeping the hue
    let keep = clamp((luma - params.threshold) / max(1.0 - params.threshold, 0.0001), 0.0, 1.0);
    return vec4<f32>(color * keep, 1.0);
}

fn tap(uv: vec2<f32>, offset: vec2<f32>, weight: f32) -> vec3<f32> {
    return (textureSample(source_tex, bloom_sampler, uv + offset).rgb + textureSample(source_tex, bloom_sampler, uv - offset).rgb) * weight;
}

// 9-tap gaussian, unrolled: lavapipe loses the device on a loop indexing a weight array
fn blur(uv: vec2<f32>, dir: vec2<f32>) -> vec4<f32> {
    let spacing = dir * params.texel * params.radius;
    var sum = textureSample(source_tex, bloom_sampler, uv).rgb * 0.227027;
    sum += tap(uv, spacing, 0.1945946);
    sum += tap(uv, spacing * 2.0, 0.1216216);
    sum += tap(uv, spacing * 3.0, 0.054054);
    sum += tap(uv, spacing * 4.0, 0.016216);
    return vec4<f32>(sum, 1.0);
}

@fragment
fn fs_blur_h(in: VSOut) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(1.0, 0.0));
}

@fragment
fn fs_blur_v(in: VSOut) -> @location(0) vec4<f32> {
    return blur(in.uv, vec2<f32>(0.0, 1.0));
}

@fragment
fn fs_composite(in: VSOut) -> @location(0) vec4<f32> {
    let scene = textureSample(source_tex, bloom_sampler, in.uv);
    let glow = textureSample(glow_tex, bloom_sampler, in.uv).rgb;
    return vec4<f32>(scene.rgb + glow * params.intensity, scene.a);
}
