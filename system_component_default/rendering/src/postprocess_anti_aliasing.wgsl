// FXAA (after Lottes' FXAA 3.11 quality preset): finds contrast edges by luma and blends across them.

struct AntiAliasingUniform {
    edge_threshold: f32,
    edge_threshold_min: f32,
    subpixel: f32,
    _pad: f32,
};

@group(0) @binding(0) var linear_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: AntiAliasingUniform;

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
const SEARCH_STEPS = 10;
// widening steps along the edge, then a guess past the last one
const GUESS = 8.0;

fn step_size(i: i32) -> f32 {
    if i < 5 {
        return 1.0;
    }
    if i == 5 {
        return 1.5;
    }
    if i < 9 {
        return 2.0;
    }
    return 4.0;
}

// the sRGB source samples as linear light; the square root brings luma close to perceived brightness
fn luma(c: vec3<f32>) -> f32 {
    return sqrt(max(dot(c, LUMA), 0.0));
}

fn luma_at(uv: vec2<f32>) -> f32 {
    return luma(textureSampleLevel(source_tex, linear_sampler, uv, 0.0).rgb);
}

@fragment
fn fs_fxaa(in: VSOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source_tex));
    let uv = in.uv;
    let center = textureSampleLevel(source_tex, linear_sampler, uv, 0.0);

    let m = luma(center.rgb);
    let n = luma_at(uv + vec2<f32>(0.0, -texel.y));
    let s = luma_at(uv + vec2<f32>(0.0, texel.y));
    let e = luma_at(uv + vec2<f32>(texel.x, 0.0));
    let w = luma_at(uv + vec2<f32>(-texel.x, 0.0));
    let lo = min(m, min(min(n, s), min(e, w)));
    let hi = max(m, max(max(n, s), max(e, w)));
    let range = hi - lo;
    if range < max(params.edge_threshold_min, hi * params.edge_threshold) {
        return center;
    }

    let ne = luma_at(uv + vec2<f32>(texel.x, -texel.y));
    let nw = luma_at(uv + vec2<f32>(-texel.x, -texel.y));
    let se = luma_at(uv + vec2<f32>(texel.x, texel.y));
    let sw = luma_at(uv + vec2<f32>(-texel.x, texel.y));

    // subpixel: how far the centre stands out from its whole neighbourhood
    let average = (2.0 * (n + s + e + w) + (ne + nw + se + sw)) / 12.0;
    let sub = smoothstep(0.0, 1.0, clamp(abs(average - m) / range, 0.0, 1.0));
    let sub_blend = sub * sub * params.subpixel;

    // a horizontal edge changes most from north to south
    let horizontal = 2.0 * abs(n + s - 2.0 * m) + abs(ne + se - 2.0 * e) + abs(nw + sw - 2.0 * w);
    let vertical = 2.0 * abs(e + w - 2.0 * m) + abs(ne + nw - 2.0 * n) + abs(se + sw - 2.0 * s);
    let is_horizontal = horizontal >= vertical;

    var across = select(texel.x, texel.y, is_horizontal);
    let positive = select(e, s, is_horizontal);
    let negative = select(w, n, is_horizontal);
    let gradient_p = abs(positive - m);
    let gradient_n = abs(negative - m);
    var opposite = positive;
    var gradient = gradient_p;
    if gradient_p < gradient_n {
        across = -across;
        opposite = negative;
        gradient = gradient_n;
    }

    // walk both ways along the edge, half a texel across it, until the luma leaves the edge's
    let across_dir = select(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), is_horizontal);
    let along = select(vec2<f32>(0.0, texel.y), vec2<f32>(texel.x, 0.0), is_horizontal);
    let edge_uv = uv + across_dir * (across * 0.5);
    let edge_luma = (m + opposite) * 0.5;
    let threshold = gradient * 0.25;

    var p_uv = edge_uv + along;
    var n_uv = edge_uv - along;
    var p_delta = luma_at(p_uv) - edge_luma;
    var n_delta = luma_at(n_uv) - edge_luma;
    var p_end = abs(p_delta) >= threshold;
    var n_end = abs(n_delta) >= threshold;
    for (var i = 1; i < SEARCH_STEPS && !(p_end && n_end); i++) {
        if !p_end {
            p_uv += along * step_size(i);
            p_delta = luma_at(p_uv) - edge_luma;
            p_end = abs(p_delta) >= threshold;
        }
        if !n_end {
            n_uv -= along * step_size(i);
            n_delta = luma_at(n_uv) - edge_luma;
            n_end = abs(n_delta) >= threshold;
        }
    }
    if !p_end {
        p_uv += along * GUESS;
    }
    if !n_end {
        n_uv -= along * GUESS;
    }

    let p_dist = select(p_uv.y - uv.y, p_uv.x - uv.x, is_horizontal);
    let n_dist = select(uv.y - n_uv.y, uv.x - n_uv.x, is_horizontal);
    let p_nearer = p_dist <= n_dist;
    let shortest = select(n_dist, p_dist, p_nearer);
    let end_delta = select(n_delta, p_delta, p_nearer);
    // blend only on the side of the edge where the luma steps the way it does at the near end
    var edge_blend = 0.0;
    if (end_delta < 0.0) != (m - edge_luma < 0.0) {
        edge_blend = 0.5 - shortest / (p_dist + n_dist);
    }

    let blend = max(edge_blend, sub_blend);
    return textureSampleLevel(source_tex, linear_sampler, uv + across_dir * (across * blend), 0.0);
}
