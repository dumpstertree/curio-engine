// Screen space ambient occlusion: visibility from the 3D pass's depth into an r8 target, then a blurred multiply over the frame.

struct AoUniform {
    radius: f32,
    intensity: f32,
    bias: f32,
    tan_half_fov: f32,
    near: f32,
    far: f32,
    aspect: f32,
    _pad: f32,
    // one texel of the full-size frame, in uv
    texel: vec2<f32>,
    _pad2: vec2<f32>,
};

@group(0) @binding(0) var ao_sampler: sampler;
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: AoUniform;
// ao pass only: the 3D pass's depth
@group(0) @binding(3) var depth_tex: texture_depth_2d;
// composite only: the visibility written by the ao pass
@group(0) @binding(4) var ao_tex: texture_2d<f32>;

const SAMPLES: i32 = 12;
// the radius in pixels is capped so a surface right at the camera does not sample the whole frame
const MAX_RADIUS_PX: f32 = 64.0;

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

fn depth_at(pixel: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth_tex));
    return textureLoad(depth_tex, clamp(pixel, vec2<i32>(0, 0), size - vec2<i32>(1, 1)), 0);
}

// view space position (camera at the origin, looking down +z) of a pixel centre at a raw depth
fn view_position(pixel: vec2<i32>, depth: f32) -> vec3<f32> {
    let z = params.near * params.far / (params.far - depth * (params.far - params.near));
    let uv = (vec2<f32>(pixel) + vec2<f32>(0.5, 0.5)) * params.texel;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    return vec3<f32>(ndc.x * params.tan_half_fov * params.aspect * z, ndc.y * params.tan_half_fov * z, z);
}

fn position_at(pixel: vec2<i32>) -> vec3<f32> {
    return view_position(pixel, depth_at(pixel));
}

// of the two neighbour differences, the one nearer in depth, so a silhouette does not bend the normal
fn closer(center: vec3<f32>, forward: vec3<f32>, backward: vec3<f32>) -> vec3<f32> {
    let a = forward - center;
    let b = center - backward;
    return select(b, a, abs(a.z) < abs(b.z));
}

@fragment
fn fs_ao(in: VSOut) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.pos.xy);
    let depth = depth_at(pixel);
    // cleared depth: sky, nothing to occlude
    if (depth >= 1.0) {
        return vec4<f32>(1.0);
    }
    let p = view_position(pixel, depth);
    let dx = closer(p, position_at(pixel + vec2<i32>(1, 0)), position_at(pixel - vec2<i32>(1, 0)));
    let dy = closer(p, position_at(pixel + vec2<i32>(0, 1)), position_at(pixel - vec2<i32>(0, 1)));
    var n = normalize(cross(dx, dy));
    n = select(n, -n, dot(n, p) > 0.0);

    // world radius projected to pixels at this depth
    let radius_px = min(params.radius / (p.z * params.tan_half_fov) * 0.5 / params.texel.y, MAX_RADIUS_PX);
    // interleaved gradient noise over a 4x4 tile, which the composite's 4x4 blur averages out
    let tile = vec2<f32>(pixel % vec2<i32>(4, 4));
    let rotation = 6.2831853 * fract(52.9829189 * fract(dot(tile, vec2<f32>(0.06711056, 0.00583715))));
    let radius_sq = params.radius * params.radius;

    var occlusion = 0.0;
    for (var i = 0; i < SAMPLES; i++) {
        // golden angle spiral, denser towards the centre
        let t = (f32(i) + 0.5) / f32(SAMPLES);
        let angle = f32(i) * 2.3999632 + rotation;
        let offset = vec2<f32>(cos(angle), sin(angle)) * sqrt(t) * max(radius_px, 1.0);
        let q = pixel + vec2<i32>(round(offset));
        let q_depth = depth_at(q);
        if (q_depth < 1.0) {
            let v = view_position(q, q_depth) - p;
            let dist_sq = dot(v, v);
            let falloff = max(1.0 - dist_sq / radius_sq, 0.0);
            occlusion += max(dot(v, n) - params.bias, 0.0) / sqrt(dist_sq + 0.0001) * falloff;
        }
    }
    // scaled so a right-angle crease shades visibly at the default radius and intensity
    let visibility = clamp(1.0 - 4.0 * occlusion / f32(SAMPLES), 0.0, 1.0);
    return vec4<f32>(visibility, visibility, visibility, 1.0);
}

// 4x4 box over the visibility: each bilinear tap sits between four texels, so 4 taps cover the 16
fn blurred_visibility(uv: vec2<f32>) -> f32 {
    let t = params.texel;
    var sum = textureSample(ao_tex, ao_sampler, uv + vec2<f32>(-1.5, -1.5) * t).r;
    sum += textureSample(ao_tex, ao_sampler, uv + vec2<f32>(0.5, -1.5) * t).r;
    sum += textureSample(ao_tex, ao_sampler, uv + vec2<f32>(-1.5, 0.5) * t).r;
    sum += textureSample(ao_tex, ao_sampler, uv + vec2<f32>(0.5, 0.5) * t).r;
    return sum * 0.25;
}

@fragment
fn fs_composite(in: VSOut) -> @location(0) vec4<f32> {
    let scene = textureSample(source_tex, ao_sampler, in.uv);
    let darken = max(1.0 - params.intensity * (1.0 - blurred_visibility(in.uv)), 0.0);
    return vec4<f32>(scene.rgb * darken, scene.a);
}
