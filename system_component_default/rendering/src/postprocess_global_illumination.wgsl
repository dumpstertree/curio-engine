// Screen space global illumination: a half resolution gather of the lit colour of nearby pixels, weighted by how the two surfaces face,
// then a depth-aware 4x4 blur that adds it over the full frame.

struct GiUniform {
    strength: f32,
    radius: f32,
    tan_half_fov: f32,
    near: f32,
    far: f32,
    aspect: f32,
    samples: u32,
    _pad: f32,
    // one texel of the full-size frame, in uv
    texel: vec2<f32>,
    _pad2: vec2<f32>,
};

// the lit frame, full resolution
@group(0) @binding(1) var source_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> params: GiUniform;
@group(0) @binding(3) var depth_tex: texture_depth_2d;
// composite only: the gather's bounced light in rgb and the receiver's view depth in a (0 for sky)
@group(0) @binding(4) var gi_tex: texture_2d<f32>;

// the radius in pixels is capped so a surface right at the camera does not sample the whole frame
const MAX_RADIUS_PX: f32 = 96.0;
const MAX_SAMPLES: u32 = 32u;
// one bright sender cannot flood its neighbours with a firefly
const MAX_SENDER: f32 = 16.0;
// scaled so a fully lit wall visibly tints the floor beside it at strength 1
const GAIN: f32 = 4.0;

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

fn clamp_full(pixel: vec2<i32>) -> vec2<i32> {
    let size = vec2<i32>(textureDimensions(depth_tex));
    return clamp(pixel, vec2<i32>(0, 0), size - vec2<i32>(1, 1));
}

fn depth_at(pixel: vec2<i32>) -> f32 {
    return textureLoad(depth_tex, clamp_full(pixel), 0);
}

fn view_z(depth: f32) -> f32 {
    return params.near * params.far / (params.far - depth * (params.far - params.near));
}

// view space position (camera at the origin, looking down +z) of a pixel centre at a raw depth
fn view_position(pixel: vec2<i32>, depth: f32) -> vec3<f32> {
    let z = view_z(depth);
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

// the surface normal from depth, turned to face the camera
fn normal_at(pixel: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
    let dx = closer(p, position_at(pixel + vec2<i32>(1, 0)), position_at(pixel - vec2<i32>(1, 0)));
    let dy = closer(p, position_at(pixel + vec2<i32>(0, 1)), position_at(pixel - vec2<i32>(0, 1)));
    let n = normalize(cross(dx, dy));
    return select(n, -n, dot(n, p) > 0.0);
}

@fragment
fn fs_gather(in: VSOut) -> @location(0) vec4<f32> {
    let half_pixel = vec2<i32>(in.pos.xy);
    let pixel = clamp_full(half_pixel * 2);
    let depth = depth_at(pixel);
    // cleared depth: sky, which neither receives nor sends
    if (depth >= 1.0) {
        return vec4<f32>(0.0);
    }
    let p = view_position(pixel, depth);
    let n = normal_at(pixel, p);

    // world radius projected to full resolution pixels at this depth
    let radius_px = clamp(params.radius / (p.z * params.tan_half_fov) * 0.5 / params.texel.y, 2.0, MAX_RADIUS_PX);
    // interleaved gradient noise over a 4x4 tile of half resolution pixels, which the composite's 4x4 blur averages out
    let tile = vec2<f32>(half_pixel % vec2<i32>(4, 4));
    let rotation = 6.2831853 * fract(52.9829189 * fract(dot(tile, vec2<f32>(0.06711056, 0.00583715))));
    let radius_sq = params.radius * params.radius;
    let samples = clamp(params.samples, 1u, MAX_SAMPLES);

    var gathered = vec3<f32>(0.0);
    for (var i = 0u; i < samples; i++) {
        // golden angle spiral, denser towards the centre
        let t = (f32(i) + 0.5) / f32(samples);
        let angle = f32(i) * 2.3999632 + rotation;
        let q = pixel + vec2<i32>(round(vec2<f32>(cos(angle), sin(angle)) * sqrt(t) * radius_px));
        let q_depth = depth_at(q);
        if (q_depth >= 1.0) {
            continue;
        }
        let pq = view_position(q, q_depth);
        let v = pq - p;
        let dist_sq = dot(v, v);
        // farther than the radius sends nothing, which also stops light reaching across a gap in depth
        if (dist_sq >= radius_sq || dist_sq < 1e-6) {
            continue;
        }
        let dir = v * inverseSqrt(dist_sq);
        // the receiver must face the sender and the sender face back; coplanar neighbours give nothing
        let facing = max(dot(n, dir), 0.0) * max(-dot(normal_at(q, pq), dir), 0.0);
        if (facing <= 0.0) {
            continue;
        }
        let sender = min(textureLoad(source_tex, clamp_full(q), 0).rgb, vec3<f32>(MAX_SENDER));
        gathered += sender * facing * (1.0 - dist_sq / radius_sq);
    }
    return vec4<f32>(gathered * (params.strength * GAIN / f32(samples)), p.z);
}

@fragment
fn fs_composite(in: VSOut) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.pos.xy);
    let scene = textureLoad(source_tex, pixel, 0);
    let depth = depth_at(pixel);
    if (depth >= 1.0) {
        return scene;
    }
    let z = view_z(depth);
    let half_size = vec2<i32>(textureDimensions(gi_tex));
    // the 4x4 half resolution texels around this pixel, so every phase of the gather's noise tile is averaged once
    let base = (pixel - vec2<i32>(1, 1)) / 2 - vec2<i32>(1, 1);
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let texel = textureLoad(gi_tex, clamp(base + vec2<i32>(x, y), vec2<i32>(0, 0), half_size - vec2<i32>(1, 1)), 0);
            // a texel from another surface in depth (or the sky) does not bleed across the silhouette
            let w = select(max(1.0 - abs(texel.a - z) / (0.05 * z), 0.0), 0.0, texel.a <= 0.0);
            sum += texel.rgb * w;
            weight += w;
        }
    }
    let indirect = select(vec3<f32>(0.0), sum / weight, weight > 0.0);
    return vec4<f32>(scene.rgb + indirect, scene.a);
}
