// Sun shafts: each seat's view rays marched through its sun shadow map at half resolution, blurred by depth, then added over the frame.
// postprocess_fog_common.wgsl is prepended.

struct SeatUniform {
    inv_view_proj: mat4x4<f32>,
    // xyz: the camera; w: how far the rays reach
    eye: vec4<f32>,
    // xyz: toward the sun; w: Henyey-Greenstein anisotropy
    to_sun: vec4<f32>,
    // rgb: sun colour * tint * intensity; a: density
    color: vec4<f32>,
    // the seat's rect in frame pixels: x, y, width, height
    viewport: vec4<f32>,
    // x, y: world curvature on x and z; z: steps
    params: vec4<f32>,
    // x, y: near and far for the stored depth; z, w: the frame size
    frame: vec4<f32>,
};

struct CompositeUniform {
    // x, y: near and far for the frame's depth, as the march stored it
    range: vec4<f32>,
};

// march: the frame depth and the seat
@group(0) @binding(0) var depth_tex: texture_depth_2d;
@group(0) @binding(1) var<uniform> seat: SeatUniform;
// the seat's sun shadow map, the same bind group the lit shader uses
@group(1) @binding(0) var<uniform> light_view_proj: mat4x4<f32>;
@group(1) @binding(1) var shadow_map: texture_depth_2d;
@group(1) @binding(2) var shadow_sampler: sampler_comparison;

// blur and composite: half resolution shafts with the linear depth they were marched to in alpha
@group(0) @binding(2) var shafts_tex: texture_2d<f32>;
@group(0) @binding(3) var source_tex: texture_2d<f32>;
@group(0) @binding(4) var<uniform> composite: CompositeUniform;
@group(0) @binding(5) var frame_depth_tex: texture_depth_2d;

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    var pos = array<vec2<f32>, 3>(vec2<f32>(-1.0, -3.0), vec2<f32>(3.0, 1.0), vec2<f32>(-1.0, 1.0));
    return vec4<f32>(pos[i], 0.0, 1.0);
}

// interleaved gradient noise (Jimenez 2014): a per-pixel offset with little low-frequency energy, so the blur hides it
fn shafts_noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// 1 where the sun reaches `world`, 0 in shadow; outside the map nothing is known to shadow it, as for lit surfaces
fn shafts_lit(world: vec3<f32>) -> f32 {
    let clip = light_view_proj * vec4<f32>(world, 1.0);
    let p = clip.xyz / clip.w;
    let uv = p.xy * 0.5 + vec2<f32>(0.5, 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || p.z > 1.0) {
        return 1.0;
    }
    return textureSampleCompareLevel(shadow_map, shadow_sampler, uv, p.z - 0.001);
}

@fragment
fn fs_march(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(depth_tex));
    let texel = min(vec2<i32>(floor(frag.xy)) * 2, size - vec2<i32>(1, 1));
    let depth = textureLoad(depth_tex, texel, 0);
    let stored = fog_linear_depth(depth, seat.frame.x, seat.frame.y);

    // the texel's place in the seat's view, then the world point the depth puts it at
    let local = (vec2<f32>(texel) + vec2<f32>(0.5, 0.5) - seat.viewport.xy) / seat.viewport.zw;
    let ndc = vec4<f32>(local.x * 2.0 - 1.0, 1.0 - local.y * 2.0, depth, 1.0);
    let h = seat.inv_view_proj * ndc;
    let surface = h.xyz / h.w;
    let eye = seat.eye.xyz;
    let ray = surface - eye;
    let length_to_surface = length(ray);
    if (length_to_surface < 1e-5) {
        return vec4<f32>(0.0, 0.0, 0.0, stored);
    }
    let dir = ray / length_to_surface;
    // the air only up to the first surface, so nothing behind it glows over it
    let reach = min(length_to_surface, seat.eye.w);

    let g = clamp(seat.to_sun.w, -0.95, 0.95);
    let cos_theta = dot(dir, seat.to_sun.xyz);
    // Henyey-Greenstein, times 4 pi so even (g = 0) scattering is 1
    let phase = (1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * cos_theta, 1e-4), 1.5);

    let steps = seat.params.z;
    let dt = reach / steps;
    let density = seat.color.a;
    let jitter = shafts_noise(frag.xy);
    var light = 0.0;
    for (var i = 0.0; i < steps; i += 1.0) {
        let t = (i + jitter) * dt;
        let p = eye + dir * t;
        // the frame is drawn bent by the world curvature, the shadow map is not: undo the bend before the lookup
        let d = p.xz - eye.xz;
        let world = vec3<f32>(p.x, p.y + seat.params.x * d.x * d.x + seat.params.y * d.y * d.y, p.z);
        light += shafts_lit(world) * exp(-density * t);
    }
    let glow = seat.color.rgb * (phase * density * dt * light);
    return vec4<f32>(glow, stored);
}

// how alike two linear depths are: 1 when equal, falling off over a tenth of the nearer one
fn shafts_depth_weight(a: f32, b: f32) -> f32 {
    let d = abs(a - b) / (0.1 * min(a, b) + 1e-3);
    return exp(-d * d);
}

// 9 taps along `axis`, gaussian and kept to texels at the centre's depth, so glow stays on its side of an edge
fn shafts_blur(frag: vec4<f32>, axis: vec2<i32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(shafts_tex));
    let c = vec2<i32>(floor(frag.xy));
    let centre = textureLoad(shafts_tex, c, 0);
    var sum = centre.rgb;
    var total = 1.0;
    for (var i = 1; i <= 4; i += 1) {
        let w = exp(-f32(i * i) / 8.0);
        let a = textureLoad(shafts_tex, clamp(c + axis * i, vec2<i32>(0, 0), size - vec2<i32>(1, 1)), 0);
        let b = textureLoad(shafts_tex, clamp(c - axis * i, vec2<i32>(0, 0), size - vec2<i32>(1, 1)), 0);
        let wa = w * shafts_depth_weight(a.a, centre.a);
        let wb = w * shafts_depth_weight(b.a, centre.a);
        sum += a.rgb * wa + b.rgb * wb;
        total += wa + wb;
    }
    return vec4<f32>(sum / total, centre.a);
}

@fragment
fn fs_blur_x(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return shafts_blur(frag, vec2<i32>(1, 0));
}

@fragment
fn fs_blur_y(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return shafts_blur(frag, vec2<i32>(0, 1));
}

// the four nearest half resolution texels, bilinear but weighted by depth; when none share the pixel's depth, the closest in depth
@fragment
fn fs_composite(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(floor(frag.xy));
    let scene = textureLoad(source_tex, c, 0);
    let depth = fog_linear_depth(textureLoad(frame_depth_tex, c, 0), composite.range.x, composite.range.y);

    let half_size = vec2<i32>(textureDimensions(shafts_tex));
    let p = (vec2<f32>(c) + vec2<f32>(0.5, 0.5)) * 0.5 - vec2<f32>(0.5, 0.5);
    let base = vec2<i32>(floor(p));
    let f = p - floor(p);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    var best = vec3<f32>(0.0);
    var best_gap = 1e30;
    for (var k = 0; k < 4; k += 1) {
        let o = vec2<i32>(k & 1, k >> 1u);
        let s = textureLoad(shafts_tex, clamp(base + o, vec2<i32>(0, 0), half_size - vec2<i32>(1, 1)), 0);
        let bx = select(1.0 - f.x, f.x, o.x == 1);
        let by = select(1.0 - f.y, f.y, o.y == 1);
        let w = bx * by * shafts_depth_weight(s.a, depth);
        sum += s.rgb * w;
        total += w;
        let gap = abs(s.a - depth);
        if (gap < best_gap) {
            best_gap = gap;
            best = s.rgb;
        }
    }
    let shafts = select(best, sum / max(total, 1e-6), total > 1e-3);
    return vec4<f32>(scene.rgb + shafts, scene.a);
}
