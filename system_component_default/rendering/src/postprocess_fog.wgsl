// === Bindings ===
// group(0) binding(0): sampler
// group(0) binding(1): color texture
// group(0) binding(2): depth texture
// group(0) binding(3): fog settings

@group(0) @binding(0)
var mySampler: sampler;

@group(0) @binding(1)
var myTexture: texture_2d<f32>;

@group(0) @binding(2)
var myDepthTex: texture_depth_2d;

// SysRecordFog's settings
struct FogParams {
    color: vec4<f32>,
    start: f32,
    end: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(3)
var<uniform> params: FogParams;

const CAMERA_NEAR: f32       = 0.1;  // must match your camera near
const CAMERA_FAR: f32        = 512.0; // must match your camera far

// --- Vertex output ---
struct VSOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// --- Fullscreen triangle ---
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
    // flip Y if offscreen texture is upside down
    out.uv.y = 1.0 - out.uv.y;

    return out;
}

// --- Linearize depth ---
fn linearizeDepth(depth: f32, near: f32, far: f32) -> f32 {
    // wgpu depth is already 0..1 (OPENGL_TO_WGPU_MATRIX), not -1..1
    return near * far / (far - depth * (far - near));
}

// --- Fragment shader: apply fog only if object exists ---
@fragment
fn fs_fullscreen(in: VSOut) -> @location(0) vec4<f32> {
    // fetch color
    let color = textureSample(myTexture, mySampler, in.uv);

    // fetch depth
    let dims_u: vec2<u32> = textureDimensions(myDepthTex);
    let coord: vec2<i32> = vec2<i32>(i32(in.uv.x * f32(dims_u.x)), i32(in.uv.y * f32(dims_u.y)));
    let depthRaw: f32 = textureLoad(myDepthTex, clamp(coord, vec2<i32>(0,0), vec2<i32>(i32(dims_u.x)-1, i32(dims_u.y)-1)), 0);

    // cleared depth: no geometry (sky or skybox), left unfogged
    if (depthRaw >= 1.0) {
        return color;
    }

    // linearize depth
    let linearDepth: f32 = linearizeDepth(depthRaw, CAMERA_NEAR, CAMERA_FAR);

    // compute fog factor (0 = near, 1 = far)
    // max() keeps an end at or before start a hard step instead of a divide by zero
    let fogFactor: f32 = clamp((linearDepth - params.start) / max(params.end - params.start, 1e-4), 0.0, 1.0);

    // mix scene color with fog color
    let finalColor: vec3<f32> = mix(color.rgb, params.color.rgb, fogFactor);

    return vec4<f32>(finalColor, color.a);
}
// @fragment
// fn fs_fullscreen(in: VSOut) -> @location(0) vec4<f32> {
//         // let color = textureSample(myTexture, mySampler, in.uv);

//     // return vec4<f32>(color.rgb, 1.0);
//     return vec4<f32>(1.0, 0.0, 1.0, 1.0); // bright magenta
// }