// Colour depth reduction: rounds each channel of the display (sRGB) value to one of `levels` steps, after adding a 4x4 Bayer threshold.

struct ColorDepthUniform {
    // steps per channel, 2..256
    levels: f32,
    // 0 plain rounding to 1 the full Bayer threshold
    strength: f32,
    // render pixels per dither cell
    scale: u32,
    _pad: u32,
};

@group(0) @binding(0) var source_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: ColorDepthUniform;

const BAYER: array<f32, 16> = array<f32, 16>(
    0.0, 8.0, 2.0, 10.0,
    12.0, 4.0, 14.0, 6.0,
    3.0, 11.0, 1.0, 9.0,
    15.0, 7.0, 13.0, 5.0,
);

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

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fs_color_depth(in: VSOut) -> @location(0) vec4<f32> {
    // the pixel position alone picks the threshold, so the pattern is fixed on screen and its cells cover whole render pixels
    let pixel = vec2<u32>(in.pos.xy);
    let scene = textureLoad(source_tex, pixel, 0);
    let cell = (pixel / max(params.scale, 1u)) % vec2<u32>(4u);
    let threshold = (BAYER[cell.y * 4u + cell.x] + 0.5) / 16.0 - 0.5;
    // quantised as shown, not in linear light, so the steps are even on screen
    let steps = params.levels - 1.0;
    let value = clamp(to_srgb(clamp(scene.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), vec3<f32>(0.0), vec3<f32>(1.0));
    let level = clamp(floor(value * steps + 0.5 + params.strength * threshold), vec3<f32>(0.0), vec3<f32>(steps));
    // snapped to the 8-bit display grid, so a level halfway between two bytes is not stored as either one from pixel to pixel
    let shown = round(level / steps * 255.0) / 255.0;
    return vec4<f32>(to_linear(shown), scene.a);
}
