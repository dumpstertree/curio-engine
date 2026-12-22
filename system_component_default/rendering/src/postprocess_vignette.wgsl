// Vignette: moves the frame toward a colour with distance from its middle, measured so the corners are at 1.

struct VignetteUniform {
    color: vec4<f32>,
    // corner amount, 0..1
    strength: f32,
    // distance where the ramp starts and where it reaches full strength (at most 1, the corners)
    inner: f32,
    outer: f32,
    // 1 a circle in pixels, 0 an ellipse following the frame
    roundness: f32,
};

@group(0) @binding(0) var color_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: VignetteUniform;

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

fn amount(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(source_tex));
    // stretching x by the aspect ratio makes equal distances equal in pixels; dividing by the scaled corner keeps the corners at 1
    let scale = mix(vec2<f32>(1.0), vec2<f32>(size.x / size.y, 1.0), params.roundness);
    let d = length((uv * 2.0 - vec2<f32>(1.0)) * scale) / length(scale);
    if d <= params.inner {
        return 0.0;
    }
    if d >= params.outer {
        return params.strength;
    }
    return params.strength * smoothstep(params.inner, params.outer, d);
}

@fragment
fn fs_vignette(in: VSOut) -> @location(0) vec4<f32> {
    let scene = textureSample(source_tex, color_sampler, in.uv);
    return vec4<f32>(mix(scene.rgb, params.color.rgb, amount(in.uv)), scene.a);
}
