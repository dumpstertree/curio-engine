// === Bindings ===
// group(0) binding(0): sampler
// group(0) binding(1): color texture
// group(0) binding(2): depth texture
// group(0) binding(3): outline settings

@group(0) @binding(0)
var mySampler: sampler;

@group(0) @binding(1)
var myTexture: texture_2d<f32>;

@group(0) @binding(2)
var myDepthTex: texture_depth_2d;

// SysRecordOutline's settings
struct OutlineParams {
    threshold: f32,
    color_edge_scale: f32,
    depth_edge_scale: f32,
    depth_threshold: f32,
    darkness: f32,
    // the first seat's camera range, to linearise depth
    near: f32,
    far: f32,
    _pad0: f32,
};

@group(0) @binding(3)
var<uniform> params: OutlineParams;

const LUMA_WEIGHTS: vec3<f32>       = vec3<f32>(0.3, 0.59, 0.11);
// a few f32 steps of raw depth near 1.0, below which a departure from the plane is rounding, not geometry
const DEPTH_NOISE: f32             = 2.5e-7;

// --- vertex output ---
struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// --- fullscreen triangle ---
@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> VSOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );

    var out: VSOut;
    out.pos = vec4<f32>(pos[i], 0.0, 1.0);

    // map NDC [-1,1] to UV [0,1]
    out.uv = (out.pos.xy + vec2<f32>(1.0, 1.0)) * 0.5;

    // flip Y if your offscreen texture is upside down
    out.uv.y = 1.0 - out.uv.y;

    return out;
}

// --- Linearize depth (depth in [0,1] -> linear view-space depth) ---
fn linearizeDepth(depth: f32, near: f32, far: f32) -> f32 {
    // wgpu depth is already 0..1 (OPENGL_TO_WGPU_MATRIX), not -1..1
    return near * far / (far - depth * (far - near));
}

// --- Sobel edge detection (color-based) ---
fn Sobel(uv: vec2<f32>) -> f32 {
    let dims_u: vec2<u32> = textureDimensions(myTexture); // returns u32
    let dims_f: vec2<f32> = vec2<f32>(f32(dims_u.x), f32(dims_u.y));
    let texel: vec2<f32> = 1.0 / dims_f;

    var gx: f32 = 0.0;
    var gy: f32 = 0.0;

    for (var xi: i32 = -1; xi <= 1; xi = xi + 1) {
        for (var yi: i32 = -1; yi <= 1; yi = yi + 1) {
            let offset = vec2<f32>(f32(xi), f32(yi)) * texel;
            let c = textureSample(myTexture, mySampler, uv + offset).rgb;
            let lum = dot(c, LUMA_WEIGHTS);

            var kx: f32 = 0.0;
            var ky: f32 = 0.0;
            if (xi == -1 && yi == -1) { kx = -1.0; ky = -1.0; }
            if (xi ==  0 && yi == -1) { kx = -2.0; ky =  0.0; }
            if (xi ==  1 && yi == -1) { kx = -1.0; ky =  1.0; }
            if (xi == -1 && yi ==  0) { kx =  0.0; ky = -2.0; }
            if (xi ==  0 && yi ==  0) { kx =  0.0; ky =  0.0; }
            if (xi ==  1 && yi ==  0) { kx =  0.0; ky =  2.0; }
            if (xi == -1 && yi ==  1) { kx =  1.0; ky = -1.0; }
            if (xi ==  0 && yi ==  1) { kx =  2.0; ky =  0.0; }
            if (xi ==  1 && yi ==  1) { kx =  1.0; ky =  1.0; }

            gx = gx + lum * kx;
            gy = gy + lum * ky;
        }
    }
    return length(vec2<f32>(gx, gy));
}

// --- Depth-based edge detection ---
// Raw depth is affine in screen space across any flat surface, so a pixel is a depth edge only where it leaves the plane
// through its two opposite neighbours; a floor or wall seen at a slant is never one, however far away it runs.
fn DepthEdge(uv: vec2<f32>) -> f32 {
    let dims_u: vec2<u32> = textureDimensions(myDepthTex);
    let max_coord: vec2<i32> = vec2<i32>(i32(dims_u.x) - 1, i32(dims_u.y) - 1);
    let coord: vec2<i32> = clamp(vec2<i32>(i32(uv.x * f32(dims_u.x)), i32(uv.y * f32(dims_u.y))), vec2<i32>(0, 0), max_coord);

    let center: f32 = textureLoad(myDepthTex, coord, 0);
    let centerLinear: f32 = linearizeDepth(center, params.near, params.far);

    var axes = array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1), vec2<i32>(1, -1));
    var maxDiff: f32 = 0.0;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        let a_coord: vec2<i32> = coord + axes[i];
        let b_coord: vec2<i32> = coord - axes[i];
        // a clamped neighbour would equal the centre and turn the slope at the screen's rim into an edge
        if (any(a_coord < vec2<i32>(0, 0)) || any(a_coord > max_coord) || any(b_coord < vec2<i32>(0, 0)) || any(b_coord > max_coord)) {
            continue;
        }
        let predicted: f32 = 0.5 * (textureLoad(myDepthTex, a_coord, 0) + textureLoad(myDepthTex, b_coord, 0));
        if (abs(predicted - center) <= DEPTH_NOISE) {
            continue;
        }
        let diff: f32 = abs(centerLinear - linearizeDepth(predicted, params.near, params.far));
        maxDiff = max(maxDiff, diff);
    }

    return step(params.depth_threshold, maxDiff) * clamp(maxDiff * params.depth_edge_scale, 0.0, 1.0);
}

// --- fragment shader ---
@fragment
fn fs_fullscreen(in: VSOut) -> @location(0) vec4<f32> {
    // color sample (if you want to overlay later)
    let color = textureSample(myTexture, mySampler, in.uv);

    let sobelStrength: f32 = clamp(Sobel(in.uv) * params.color_edge_scale, 0.0, 1.0);
    let depthStrength: f32 = DepthEdge(in.uv);
    let combined: f32 = max(sobelStrength, depthStrength);

    if (combined < params.threshold) {
        return vec4<f32>(color.rgb, 1.0);
    }

    return vec4<f32>(color.rgb * (1.0 - params.darkness), 1.0);
}
