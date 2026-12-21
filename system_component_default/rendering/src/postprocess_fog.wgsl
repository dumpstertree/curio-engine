// postprocess_fog_common.wgsl is prepended.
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
    // the first seat's camera range, to linearise depth
    near: f32,
    far: f32,
};

@group(0) @binding(3)
var<uniform> params: FogParams;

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

// --- Fragment shader: apply fog only if object exists ---
@fragment
fn fs_fullscreen(in: VSOut) -> @location(0) vec4<f32> {
    // fetch color
    let color = textureSample(myTexture, mySampler, in.uv);

    let depthRaw: f32 = fog_load_depth(myDepthTex, in.uv);

    // cleared depth: no geometry (sky or skybox), left unfogged
    if (depthRaw >= 1.0) {
        return color;
    }

    let fogFactor: f32 = fog_ramp(fog_linear_depth(depthRaw, params.near, params.far), params.start, params.end);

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