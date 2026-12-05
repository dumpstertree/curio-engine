// Tone mapping then colour grading, in linear light, in one fullscreen pass; each half is switched by its record.

struct ColorUniform {
    // 2^exposure, applied before the curve
    exposure_scale: f32,
    // 0 none, 1 reinhard, 2 aces
    curve: u32,
    tone_on: u32,
    grade_on: u32,
    contrast: f32,
    saturation: f32,
    temperature: f32,
    tint: f32,
    lift: f32,
    gamma: f32,
    gain: f32,
    _pad: f32,
};

@group(0) @binding(0) var color_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: ColorUniform;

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

const LUMA = vec3<f32>(0.2126, 0.7152, 0.0722);
const MID_GREY = 0.18;

fn tone_map(c: vec3<f32>) -> vec3<f32> {
    let x = max(c * params.exposure_scale, vec3<f32>(0.0));
    if params.curve == 1u {
        return x / (x + vec3<f32>(1.0));
    }
    if params.curve == 2u {
        return (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    }
    return x;
}

fn grade(c_in: vec3<f32>) -> vec3<f32> {
    // white balance: warm lifts red over blue, tint trades green for magenta
    var c = c_in * vec3<f32>(1.0 + 0.2 * params.temperature, 1.0 - 0.2 * params.tint, 1.0 - 0.2 * params.temperature);
    c = params.gain * (c + params.lift * (vec3<f32>(1.0) - c));
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / max(params.gamma, 0.0001)));
    // contrast pivots on mid grey so it keeps the frame's overall brightness
    c = MID_GREY * pow(c / MID_GREY, vec3<f32>(params.contrast));
    let luma = dot(c, LUMA);
    return mix(vec3<f32>(luma), c, params.saturation);
}

@fragment
fn fs_color(in: VSOut) -> @location(0) vec4<f32> {
    let scene = textureSample(source_tex, color_sampler, in.uv);
    var c = scene.rgb;
    if params.tone_on != 0u {
        c = tone_map(c);
    }
    if params.grade_on != 0u {
        c = grade(c);
    }
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), scene.a);
}
