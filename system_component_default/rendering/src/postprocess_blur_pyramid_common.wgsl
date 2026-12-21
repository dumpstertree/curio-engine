// Shared by the blur pyramid and the passes that feed it: the fullscreen triangle and the pyramid's filters (Jimenez, SIGGRAPH 2014).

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

fn pyramid_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// a box of four bilinear taps; with karis, weighted by 1 / (1 + luma) so one very bright texel cannot flicker the whole level
fn pyramid_box(tex: texture_2d<f32>, smp: sampler, uv: vec2<f32>, t: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, d: vec2<f32>, karis: bool) -> vec4<f32> {
    let sum = (textureSample(tex, smp, uv + a * t).rgb + textureSample(tex, smp, uv + b * t).rgb + textureSample(tex, smp, uv + c * t).rgb + textureSample(tex, smp, uv + d * t).rgb) * 0.25;
    let w = select(1.0, 1.0 / (1.0 + pyramid_luma(sum)), karis);
    return vec4<f32>(sum * w, w);
}

// 13 taps into a target half the source's size: a centre box and four overlapping corner boxes; unrolled, as lavapipe loses the device on indexed weight arrays
fn pyramid_downsample(tex: texture_2d<f32>, smp: sampler, uv: vec2<f32>, karis: bool) -> vec3<f32> {
    return pyramid_downsample_step(tex, smp, uv, karis, 1.0);
}

// the same 13 taps `step` source texels apart: 2 reaches a target a quarter of the source's size in one pass
fn pyramid_downsample_step(tex: texture_2d<f32>, smp: sampler, uv: vec2<f32>, karis: bool, step: f32) -> vec3<f32> {
    let t = step / vec2<f32>(textureDimensions(tex));
    let centre = pyramid_box(tex, smp, uv, t, vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, 1.0), karis) * 0.5;
    let tl = pyramid_box(tex, smp, uv, t, vec2<f32>(-2.0, -2.0), vec2<f32>(0.0, -2.0), vec2<f32>(-2.0, 0.0), vec2<f32>(0.0, 0.0), karis) * 0.125;
    let tr = pyramid_box(tex, smp, uv, t, vec2<f32>(0.0, -2.0), vec2<f32>(2.0, -2.0), vec2<f32>(0.0, 0.0), vec2<f32>(2.0, 0.0), karis) * 0.125;
    let bl = pyramid_box(tex, smp, uv, t, vec2<f32>(-2.0, 0.0), vec2<f32>(0.0, 0.0), vec2<f32>(-2.0, 2.0), vec2<f32>(0.0, 2.0), karis) * 0.125;
    let br = pyramid_box(tex, smp, uv, t, vec2<f32>(0.0, 0.0), vec2<f32>(2.0, 0.0), vec2<f32>(0.0, 2.0), vec2<f32>(2.0, 2.0), karis) * 0.125;
    let sum = centre + tl + tr + bl + br;
    return sum.rgb / max(sum.a, 0.0001);
}

// 3x3 tent over the smaller level, `scale` source texels per step
fn pyramid_upsample(tex: texture_2d<f32>, smp: sampler, uv: vec2<f32>, scale: f32) -> vec3<f32> {
    let t = scale / vec2<f32>(textureDimensions(tex));
    var sum = textureSample(tex, smp, uv).rgb * 4.0;
    sum += (textureSample(tex, smp, uv + vec2<f32>(-t.x, 0.0)).rgb + textureSample(tex, smp, uv + vec2<f32>(t.x, 0.0)).rgb + textureSample(tex, smp, uv + vec2<f32>(0.0, -t.y)).rgb + textureSample(tex, smp, uv + vec2<f32>(0.0, t.y)).rgb) * 2.0;
    sum += textureSample(tex, smp, uv + vec2<f32>(-t.x, -t.y)).rgb + textureSample(tex, smp, uv + vec2<f32>(t.x, -t.y)).rgb + textureSample(tex, smp, uv + vec2<f32>(-t.x, t.y)).rgb + textureSample(tex, smp, uv + vec2<f32>(t.x, t.y)).rgb;
    return sum / 16.0;
}
