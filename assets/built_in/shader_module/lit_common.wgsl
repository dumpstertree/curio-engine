// What the lit and vegetation shaders share, joined in front of each by Shaders, so both stand in the same light.
// ----------------- Camera -----------------
struct Camera {
    view_pos: vec4<f32>,
    view_proj: mat4x4<f32>,
    // x, y: curvature strength along world x and z
    curvature: vec4<f32>,
    // the scene's wind (SysRecordWind): the way it blows on x and z, its strength, and the time it has swayed for
    wind: vec4<f32>,
    // how far its gusts have travelled, in gusts, how many gusts there are to a metre, and their share of the strength
    gust: vec4<f32>,
}


@group(1) @binding(0)
var<uniform> camera: Camera;

// Drops a world position by the world curvature, with distance from the camera on x and z.
fn curve_world(world: vec3<f32>) -> vec3<f32> {
    let d = world.xz - camera.view_pos.xz;
    return vec3<f32>(world.x, world.y - camera.curvature.x * d.x * d.x - camera.curvature.y * d.y * d.y, world.z);
}

// ----------------- Vertex Input -----------------
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv0: vec2<f32>,
    @location(4) uv1: vec2<f32>,
}

struct InstanceInput {
    @location(5) model_matrix_0: vec4<f32>,
    @location(6) model_matrix_1: vec4<f32>,
    @location(7) model_matrix_2: vec4<f32>,
    @location(8) model_matrix_3: vec4<f32>,
    @location(9) tint: vec4<f32>,
}

// ----------------- Shadow Uniform -----------------
struct ShadowCamera {
    light_view_proj: mat4x4<f32>,
}
struct ColorUniform {
    color: vec4<f32>,
}
@group(3) @binding(0)
var<uniform> shadow_camera: ShadowCamera;

// ----------------- Colors -----------------
@group(0) @binding(0)
var<uniform> tint_data:ColorUniform;

// ----------------- Textures -----------------
@group(0) @binding(1)
var t_diffuse: texture_2d<f32>;
@group(0) @binding(2)
var s_diffuse: sampler;

// ----------------- Shadow Map -----------------
@group(3) @binding(1)
var shadow_map: texture_depth_2d;
@group(3) @binding(2)
var shadow_sampler: sampler_comparison;
// point light shadows: a layer per shadowed light, its six cube faces in a 3x2 grid, depth = distance / radius
@group(3) @binding(3)
var point_shadow_atlas: texture_depth_2d_array;

// ----------------- Lights -----------------
struct GpuLight {
    position: vec4<f32>,
    color_intensity: vec4<f32>,
    direction_radius: vec4<f32>,
    // x = falloff (point lights), y = point shadow atlas layer (-1 none), z = shadow strength
    params: vec4<f32>,
};

struct LightBuffer {
    @align(16)
    count: u32,
    @align(16)
    lights: array<GpuLight, 16>,
    // rgb = colour, a = strength (SysRecordAmbient)
    ambient: vec4<f32>,
};

@group(2) @binding(0)
var<storage, read> light_buffer: LightBuffer;

const SHADOW_STRENGTH: f32 = 0.75;

// ----------------- Shadow Calculation -----------------
fn compute_shadow_factor(shadow_pos: vec4<f32>) -> f32 {
    let proj_coords = shadow_pos.xyz / shadow_pos.w;
    let uv = proj_coords.xy * 0.5 + vec2<f32>(0.5, 0.5);
    let depth = proj_coords.z;

    // outside the map's volume (beyond the shadow distance) nothing is known to occlude it
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || depth > 1.0) {
        return 1.0;
    }

    return textureSampleCompare(shadow_map, shadow_sampler, uv, depth - 0.001);
}

// ----------------- Point Light Shadows -----------------
// Mirrors POINT_SHADOW_FACES in point_shadow_atlas.rs: each face's forward, up and right.
fn point_shadow_face_basis(face: u32) -> mat3x3<f32> {
    switch (face) {
        case 0u: { return mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0)); }
        case 1u: { return mat3x3<f32>(vec3<f32>(-1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0)); }
        case 2u: { return mat3x3<f32>(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(1.0, 0.0, 0.0)); }
        case 3u: { return mat3x3<f32>(vec3<f32>(0.0, -1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0)); }
        case 4u: { return mat3x3<f32>(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0)); }
        default: { return mat3x3<f32>(vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0)); }
    }
}

// One comparison tap along direction `d` from the light: 1 where nothing nearer than `reference` blocks it.
fn point_shadow_tap(d: vec3<f32>, layer: i32, reference: f32) -> f32 {
    let a = abs(d);
    var face = 0u;
    if (a.x >= a.y && a.x >= a.z) {
        face = select(1u, 0u, d.x > 0.0);
    } else if (a.y >= a.z) {
        face = select(3u, 2u, d.y > 0.0);
    } else {
        face = select(5u, 4u, d.z > 0.0);
    }
    let basis = point_shadow_face_basis(face);
    let depth = dot(basis[0], d);
    let ndc = vec2<f32>(dot(basis[2], d), dot(basis[1], d)) / depth;
    // kept half a texel inside the face so filtering never reads the neighbouring face
    let size = vec2<f32>(textureDimensions(point_shadow_atlas).xy);
    let face_texels = size.y * 0.5;
    let local = clamp(vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5), vec2<f32>(0.5 / face_texels), vec2<f32>(1.0 - 0.5 / face_texels));
    let uv = (vec2<f32>(f32(face % 3u), f32(face / 3u)) + local) * vec2<f32>(1.0 / 3.0, 0.5);
    return textureSampleCompareLevel(point_shadow_atlas, shadow_sampler, uv, layer, reference);
}

// How much of a point light reaches `world_pos` (0 = fully blocked), filtered over a 3x3 grid of taps around the
// direction, with the point pushed along the normal and the reference pulled in by a texel to avoid acne.
fn compute_point_shadow(light: GpuLight, world_pos: vec3<f32>, N: vec3<f32>) -> f32 {
    return point_shadow_pushed(light, world_pos, N, dot(N, normalize(light.position.xyz - world_pos)));
}

// The same for a point pushed along `push`, on a surface `facing` turned to the light by that cosine.
fn point_shadow_pushed(light: GpuLight, world_pos: vec3<f32>, push: vec3<f32>, facing: f32) -> f32 {
    let radius = light.direction_radius.w;
    let to_point = world_pos - light.position.xyz;
    let dist = length(to_point);
    let face_texels = f32(textureDimensions(point_shadow_atlas).y) * 0.5;
    // a texel's width in world units at this distance (a face spans 90 degrees)
    let texel = 2.0 * dist / face_texels;
    let n_dot_l = clamp(facing, 0.0, 1.0);
    let slope = sqrt(1.0 - n_dot_l * n_dot_l) / max(n_dot_l, 0.2);
    let p = world_pos + push * texel * 1.5;
    let d = p - light.position.xyz;
    let reference = (length(d) - texel * (1.0 + slope)) / radius;
    let forward = normalize(d);
    let helper = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(forward.y) > 0.9);
    let tangent = normalize(cross(helper, forward)) * texel;
    let bitangent = normalize(cross(forward, tangent)) * texel;
    let layer = i32(light.params.y);
    var lit = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            lit += point_shadow_tap(d + tangent * f32(x) + bitangent * f32(y), layer, reference);
        }
    }
    return mix(1.0, lit / 9.0, saturate(light.params.z));
}

// ----------------- Lighting -----------------
// Point light falloff: the distance curve, scaled by `falloff`, times a window that reaches 0 with zero slope at `radius`.
// The window's 8th power keeps it within 1% of the bare curve inside half the radius.
fn point_light_attenuation(dist: f32, radius: f32, falloff: f32) -> f32 {
    if (radius <= 0.0) {
        return 0.0;
    }
    let x = saturate(dist / radius);
    let x2 = x * x;
    let x4 = x2 * x2;
    let edge = saturate(1.0 - x4 * x4);
    let d = dist * max(falloff, 0.0);
    return edge * edge / (1.0 + 0.09 * d + 0.032 * d * d);
}

// One light as it arrives at a point, before any shadow.
struct LightHere {
    // the way to it
    L: vec3<f32>,
    radiance: vec3<f32>,
    sun: bool,
    reaches: bool,
}

fn light_at(i: u32, world_pos: vec3<f32>) -> LightHere {
    let light = light_buffer.lights[i];
    let radiance = light.color_intensity.rgb * light.color_intensity.a;
    let light_type = u32(light.position.w);
    if (light_type == 0u) {
        return LightHere(normalize(-light.direction_radius.xyz), radiance, true, true);
    }
    let L_vec = light.position.xyz - world_pos;
    let dist = length(L_vec);
    let reaches = light_type == 1u && dist < light.direction_radius.w;
    return LightHere(normalize(L_vec), radiance * point_light_attenuation(dist, light.direction_radius.w, light.params.x), false, reaches);
}

fn compute_forward_lighting(
    N: vec3<f32>,
    V: vec3<f32>,
    world_pos: vec3<f32>,
    shadow_factor: f32
) -> vec3<f32> {
    var unshadowed: array<f32, 16>;
    for (var i = 0u; i < 16u; i = i + 1u) {
        unshadowed[i] = 1.0;
    }
    return compute_forward_lighting_shadowed(N, V, world_pos, shadow_factor, unshadowed);
}

// `point_shadows[i]` scales light i (1 = unblocked), so the lighting itself never reads the point shadow atlas.
fn compute_forward_lighting_shadowed(
    N: vec3<f32>,
    V: vec3<f32>,
    world_pos: vec3<f32>,
    shadow_factor: f32,
    point_shadows: array<f32, 16>
) -> vec3<f32> {
    var total_light = vec3<f32>(0.0);
    let count = light_buffer.count;

    // blend shadow_factor based on strength
    let final_shadow = mix(1.0, shadow_factor, SHADOW_STRENGTH);

    for (var i = 0u; i < count; i = i + 1u) {
        let light = light_at(i, world_pos);
        if (!light.reaches) {
            continue;
        }
        let diff = max(dot(N, light.L), 0.0);
        let H = normalize(light.L + V);
        let spec = pow(max(dot(N, H), 0.0), 32.0);
        // The sun's shadow map never occludes point lights; their own shadows come in point_shadows.
        let shadow = select(point_shadows[i], final_shadow, light.sun);
        total_light += light.radiance * (diff + spec * 0.3) * shadow;
    }

    return light_buffer.ambient.rgb * light_buffer.ambient.a + total_light;
}

