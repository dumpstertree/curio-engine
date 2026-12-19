// Particles: one instanced quad per particle, corners built from the instance's centre and half-axes.
struct Camera {
    view_pos: vec4<f32>,
    view_proj: mat4x4<f32>,
    // x, y: curvature strength along world x and z
    curvature: vec4<f32>,
}
@group(1) @binding(0)
var<uniform> camera: Camera;

// Drops a world position by the world curvature, with distance from the camera on x and z.
fn curve_world(world: vec3<f32>) -> vec3<f32> {
    let d = world.xz - camera.view_pos.xz;
    return vec3<f32>(world.x, world.y - camera.curvature.x * d.x * d.x - camera.curvature.y * d.y * d.y, world.z);
}

@group(0) @binding(0)
var t_particle: texture_2d<f32>;
@group(0) @binding(1)
var s_particle: sampler;

struct Instance {
    @location(0) center: vec4<f32>,
    // w is 1 for a soft round dot (no texture), 0 otherwise
    @location(1) axis_x: vec4<f32>,
    @location(2) axis_y: vec4<f32>,
    @location(3) color: vec4<f32>,
    // left, top, right, bottom
    @location(4) uv: vec4<f32>,
}

struct VsOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) round: f32,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let c = corners[index];
    let world = instance.center.xyz + instance.axis_x.xyz * c.x + instance.axis_y.xyz * c.y;
    let t = c * 0.5 + vec2<f32>(0.5, 0.5);

    var out: VsOut;
    out.clip_position = camera.view_proj * vec4<f32>(curve_world(world), 1.0);
    // the top of the quad (c.y = 1) samples the top of the texture rectangle
    out.uv = vec2<f32>(mix(instance.uv.x, instance.uv.z, t.x), mix(instance.uv.w, instance.uv.y, t.y));
    out.corner = c;
    // authored colours are sRGB; the target converts back on write
    out.color = vec4<f32>(pow(max(instance.color.rgb, vec3<f32>(0.0)), vec3<f32>(2.2)), instance.color.a);
    out.round = instance.axis_x.w;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSample(t_particle, s_particle, in.uv);
    let dot = pow(saturate(1.0 - length(in.corner)), 1.5);
    let mask = mix(1.0, dot, in.round);
    let color = texel * in.color;
    let alpha = color.a * mask;
    if alpha <= 0.002 {
        discard;
    }
    return vec4<f32>(color.rgb, alpha);
}
