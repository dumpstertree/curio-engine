// Painterly strokes laid out in each object's own (scaled) space, so they move with it: each pixel joins one stroke per
// projection plane, takes the normal and palette colour picked at that stroke's centre, and is lit with wrapped, banded light.

// Camera
struct Camera {
    view_pos: vec4<f32>,
    view_proj: mat4x4<f32>,
    // x, y: curvature strength along world x and z
    curvature: vec4<f32>,
}
@group(1) @binding(0)
var<uniform> camera: Camera;

fn curve_world(world: vec3<f32>) -> vec3<f32> {
    let d = world.xz - camera.view_pos.xz;
    return vec3<f32>(world.x, world.y - camera.curvature.x * d.x * d.x - camera.curvature.y * d.y * d.y, world.z);
}

// Inputs
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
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
struct PaintInput {
    @location(10) direction: vec3<f32>,
    @location(11) stretch: vec2<f32>,
}

struct VSOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv0: vec2<f32>,
    @location(1) object_pos: vec3<f32>,
    @location(2) object_normal: vec3<f32>,
    @location(3) world_pos: vec3<f32>,
    @location(4) shadow_pos: vec4<f32>,
    @location(5) tint: vec4<f32>,
    @location(6) direction: vec3<f32>,
    @location(7) stretch: vec2<f32>,
    @location(8) @interpolate(flat) object_scale: vec3<f32>,
    @location(9) @interpolate(flat) axis_x: vec3<f32>,
    @location(10) @interpolate(flat) axis_y: vec3<f32>,
    @location(11) @interpolate(flat) axis_z: vec3<f32>,
}

// Uniforms and textures
struct ColorUniform {
    color: vec4<f32>,
}
struct PainterlySettings {
    // density, variance, direction offset, direction rotation
    stroke: vec4<f32>,
    // stretch amount, facet amount, colour smear, colour shift
    fill: vec4<f32>,
    // light wrap, per-stroke light, unused, unused
    light: vec4<f32>,
    shadow_tint: vec4<f32>,
    light_tint: vec4<f32>,
}
struct PaintBounds {
    min: vec4<f32>,
    size: vec4<f32>,
}
@group(0) @binding(0) var<uniform> tint_data: ColorUniform;
@group(0) @binding(1) var t_palette: texture_2d<f32>;
@group(0) @binding(2) var s_palette: sampler;
@group(0) @binding(3) var<uniform> settings: PainterlySettings;
@group(0) @binding(4) var<uniform> bounds: PaintBounds;
@group(0) @binding(5) var t_normal_volume: texture_3d<f32>;
@group(0) @binding(6) var s_normal_volume: sampler;
@group(0) @binding(7) var t_uv_volume: texture_3d<f32>;
@group(0) @binding(8) var s_uv_volume: sampler;

// Lights and shadow (as lit.wgsl)
struct GpuLight {
    position: vec4<f32>,
    color_intensity: vec4<f32>,
    direction_radius: vec4<f32>,
};
struct LightBuffer {
    @align(16)
    count: u32,
    @align(16)
    lights: array<GpuLight, 16>,
};
@group(2) @binding(0)
var<storage, read> light_buffer: LightBuffer;

struct ShadowCamera {
    light_view_proj: mat4x4<f32>,
}
@group(3) @binding(0) var<uniform> shadow_camera: ShadowCamera;
@group(3) @binding(1) var shadow_map: texture_depth_2d;
@group(3) @binding(2) var shadow_sampler: sampler_comparison;

const SHADOW_STRENGTH: f32 = 0.75;
// cells per object-space unit at stroke density 1
const CELLS_PER_UNIT: f32 = 1.7;
// the layout grid is turned off the object's axes so strokes do not line up with edges
const LAYOUT_ANGLE: f32 = 0.5934;
const PI: f32 = 3.14159265;

// Vertex
@vertex
fn vs_main(model: VertexInput, instance: InstanceInput, paint: PaintInput) -> VSOut {
    let m = mat4x4<f32>(instance.model_matrix_0, instance.model_matrix_1, instance.model_matrix_2, instance.model_matrix_3);
    let world_position = m * vec4<f32>(model.position, 1.0);
    let scale = max(vec3<f32>(length(m[0].xyz), length(m[1].xyz), length(m[2].xyz)), vec3<f32>(1.0e-6));

    var out: VSOut;
    out.clip_position = camera.view_proj * vec4<f32>(curve_world(world_position.xyz), 1.0);
    out.uv0 = model.uv0;
    out.object_pos = model.position;
    out.object_normal = model.normal;
    out.world_pos = world_position.xyz;
    out.shadow_pos = shadow_camera.light_view_proj * world_position;
    out.tint = instance.tint;
    out.direction = paint.direction;
    out.stretch = paint.stretch;
    out.object_scale = scale;
    out.axis_x = m[0].xyz / scale.x;
    out.axis_y = m[1].xyz / scale.y;
    out.axis_z = m[2].xyz / scale.z;
    return out;
}

// Hashing
fn pcg3(v_in: vec3<u32>) -> vec3<u32> {
    var v = v_in * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v;
}
fn unit3(v: vec3<u32>) -> vec3<f32> {
    return vec3<f32>(v >> vec3<u32>(8u)) / 16777216.0;
}

// Stroke layout
struct Stroke {
    // 0 when no stroke covers the pixel
    coverage: f32,
    // the stroke's centre, in the plane's coordinates
    centre: vec2<f32>,
    // value jitter, hue jitter, light band offset
    seed: vec3<f32>,
}

fn rotate2(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

// The winning stroke at point `p` of one projection plane: of the four nearest cells' strokes that cover it, the one with
// the highest priority. Priority is fixed per stroke, so overlaps never change with the camera.
fn plane_stroke(p: vec2<f32>, direction: vec2<f32>, stretch: vec2<f32>, plane: u32) -> Stroke {
    let density = max(settings.stroke.x, 0.01);
    let variance = settings.stroke.y;
    let cell_size = 1.0 / (CELLS_PER_UNIT * density);
    let q = rotate2(p, LAYOUT_ANGLE);
    let g = q / cell_size;
    let base = vec2<i32>(floor(g - 0.5));
    let has_direction = length(direction) > 1.0e-3;
    let field_angle = atan2(direction.y, direction.x) + LAYOUT_ANGLE + settings.stroke.w;

    var best: Stroke;
    best.coverage = 0.0;
    var best_priority = -1.0;
    for (var i = 0; i < 4; i = i + 1) {
        let cell = base + vec2<i32>(i & 1, i >> 1u);
        let a = pcg3(vec3<u32>(bitcast<u32>(cell.x), bitcast<u32>(cell.y), plane));
        let b = pcg3(a);
        let c = pcg3(b);
        let r1 = unit3(a);
        let r2 = unit3(b);
        let r3 = unit3(c);

        let centre = (vec2<f32>(cell) + 0.5 + (r1.xy - 0.5) * 0.5 * variance) * cell_size;
        let half_length = cell_size * 0.75 * (1.0 + (r1.z - 0.5) * variance) * stretch.x;
        let half_width = cell_size * 0.42 * (1.0 + (r2.x - 0.5) * variance) * stretch.y;
        let angle = select(r2.y * PI, field_angle + (r2.y - 0.5) * settings.stroke.z, has_direction);
        let local = rotate2(q - centre, -angle);
        let coverage = (1.0 - smoothstep(0.82, 1.0, abs(local.x) / half_length)) * (1.0 - smoothstep(0.7, 1.0, abs(local.y) / half_width));
        if (coverage > 0.5 && r2.z > best_priority) {
            best_priority = r2.z;
            best.coverage = coverage;
            best.centre = rotate2(centre, -LAYOUT_ANGLE);
            best.seed = r3;
        }
    }
    return best;
}

// One plane's contribution: its stroke, and the normal and palette UV picked at the stroke's centre.
struct PlaneResult {
    coverage: f32,
    normal: vec3<f32>,
    uv: vec2<f32>,
    seed: vec3<f32>,
}

fn plane_result(axis: u32, scaled_pos: vec3<f32>, scaled_normal: vec3<f32>, scaled_dir: vec3<f32>, stretch: vec2<f32>, scale: vec3<f32>) -> PlaneResult {
    // the plane's two in-plane axes, as indices into xyz
    let u_axis = select(0u, 1u, axis == 0u);
    let v_axis = select(2u, 1u, axis == 2u);
    let p = vec2<f32>(scaled_pos[u_axis], scaled_pos[v_axis]);
    let dir = vec2<f32>(scaled_dir[u_axis], scaled_dir[v_axis]);
    let stroke = plane_stroke(p, dir, stretch, axis);

    var out: PlaneResult;
    out.coverage = stroke.coverage;
    out.seed = stroke.seed;
    if (stroke.coverage <= 0.0) {
        return out;
    }
    // walk from the pixel to the stroke centre along the surface's tangent plane
    let offset2 = stroke.centre - p;
    var offset = vec3<f32>(0.0);
    offset[u_axis] = offset2.x;
    offset[v_axis] = offset2.y;
    let n_axis = scaled_normal[axis];
    let reach = length(offset2) * 2.0;
    offset[axis] = clamp(-dot(scaled_normal, offset) / select(n_axis, 1.0e-3, abs(n_axis) < 1.0e-3), -reach, reach);
    let centre = (scaled_pos + offset) / scale;
    let uvw = clamp((centre - bounds.min.xyz) / bounds.size.xyz, vec3<f32>(0.0), vec3<f32>(1.0));
    out.normal = textureSampleLevel(t_normal_volume, s_normal_volume, uvw, 0.0).xyz;
    out.uv = textureSampleLevel(t_uv_volume, s_uv_volume, uvw, 0.0).xy;
    return out;
}

// Colour
// turns a colour around the grey axis
fn hue_shift(c: vec3<f32>, angle: f32) -> vec3<f32> {
    let k = vec3<f32>(0.57735);
    let cos_a = cos(angle);
    return c * cos_a + cross(k, c) * sin(angle) + k * dot(k, c) * (1.0 - cos_a);
}

// three flat bands (0, 0.5, 1) below full light; above it the light passes unbanded so bright lights still read
fn band(x: f32) -> f32 {
    return select(floor(clamp(x, 0.0, 0.999) * 3.0) * 0.5, x, x >= 1.0);
}

// Lighting
fn compute_shadow_factor(shadow_pos: vec4<f32>) -> f32 {
    let proj_coords = shadow_pos.xyz / shadow_pos.w;
    let uv = proj_coords.xy * 0.5 + vec2<f32>(0.5, 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return 1.0;
    }
    // the level form has no uniform-control-flow rule, so it is safe after the per-plane branches
    return textureSampleCompareLevel(shadow_map, shadow_sampler, uv, proj_coords.z - 0.001);
}

// the summed wrapped-diffuse light: rgb colour and its scalar strength
fn wrapped_light(N: vec3<f32>, world_pos: vec3<f32>, shadow_factor: f32) -> vec4<f32> {
    let wrap = settings.light.x;
    let final_shadow = mix(1.0, shadow_factor, SHADOW_STRENGTH);
    var rgb = vec3<f32>(0.0);
    for (var i = 0u; i < light_buffer.count; i = i + 1u) {
        let light = light_buffer.lights[i];
        let light_type = u32(light.position.w);
        let colour = light.color_intensity.rgb * light.color_intensity.a;
        if (light_type == 0u) {
            let L = normalize(-light.direction_radius.xyz);
            rgb += colour * max((dot(N, L) + wrap) / (1.0 + wrap), 0.0) * final_shadow;
        } else if (light_type == 1u) {
            let to_light = light.position.xyz - world_pos;
            let dist = length(to_light);
            if (dist < light.direction_radius.w) {
                let attenuation = 1.0 / (1.0 + 0.09 * dist + 0.032 * dist * dist);
                rgb += colour * attenuation * max((dot(N, to_light / dist) + wrap) / (1.0 + wrap), 0.0);
            }
        }
    }
    return vec4<f32>(rgb, max(rgb.r, max(rgb.g, rgb.b)));
}

// Fragment
@fragment
fn fs_main(in: VSOut) -> @location(0) vec4<f32> {
    let scale = in.object_scale;
    let scaled_pos = in.object_pos * scale;
    let smooth_normal = normalize(in.object_normal);
    // normals and directions in the scaled object space the strokes are laid out in
    let scaled_normal = normalize(smooth_normal / scale);
    let scaled_dir = in.direction * scale;
    let stretch_amount = settings.fill.x;
    let stretch = clamp(mix(vec2<f32>(1.0), in.stretch, stretch_amount), vec2<f32>(0.6), vec2<f32>(1.45));

    // biplanar: the two planes the normal faces most, the weakest faded out so planes never meet in a hard seam
    var w = pow(abs(smooth_normal), vec3<f32>(4.0));
    w = w / max(w.x + w.y + w.z, 1.0e-6);
    w = max(w - min(w.x, min(w.y, w.z)), vec3<f32>(0.0));
    w = w / max(w.x + w.y + w.z, 1.0e-6);

    // alpha cut-outs follow the texture per pixel, as in lit.wgsl, so a card's transparent part never paints
    let pixel_sample = textureSampleLevel(t_palette, s_palette, in.uv0, 0.0);
    if (pixel_sample.a < 0.5) {
        discard;
    }
    let pixel_albedo = pixel_sample.rgb;
    let facet = settings.fill.y;
    let smear = settings.fill.z;
    var normal = vec3<f32>(0.0);
    var albedo = vec3<f32>(0.0);
    var coverage = 0.0;
    var seed = vec3<f32>(0.5);
    var strongest = -1.0;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        if (w[axis] <= 0.0) {
            continue;
        }
        let r = plane_result(axis, scaled_pos, scaled_normal, scaled_dir, stretch, scale);
        var plane_normal = smooth_normal;
        var plane_albedo = pixel_albedo;
        if (r.coverage > 0.0) {
            let picked = select(smooth_normal, normalize(r.normal), length(r.normal) > 1.0e-3);
            plane_normal = normalize(mix(smooth_normal, picked, facet * r.coverage));
            // a centre on a transparent texel (often black) keeps the pixel's own colour
            let picked_colour = textureSampleLevel(t_palette, s_palette, r.uv, 0.0);
            let take = select(0.0, smear * r.coverage, picked_colour.a >= 0.5);
            plane_albedo = mix(pixel_albedo, picked_colour.rgb, take);
        }
        normal += plane_normal * w[axis];
        albedo += plane_albedo * w[axis];
        coverage += r.coverage * w[axis];
        if (w[axis] > strongest) {
            strongest = w[axis];
            seed = r.seed;
        }
    }

    // per-stroke value and hue nudge
    let shift = settings.fill.w * coverage;
    albedo = albedo * (1.0 + (seed.x - 0.5) * shift * 0.5);
    albedo = max(hue_shift(albedo, (seed.y - 0.5) * shift * 0.6), vec3<f32>(0.0));

    // object normal to world: the model's rotation over its scale (the inverse transpose of rotation times scale)
    let n_obj = normalize(normal) / scale;
    let N = normalize(in.axis_x * n_obj.x + in.axis_y * n_obj.y + in.axis_z * n_obj.z);
    let light = wrapped_light(N, in.world_pos, compute_shadow_factor(in.shadow_pos));
    let strength = light.w;
    let hue = select(vec3<f32>(1.0), light.rgb / max(strength, 1.0e-4), strength > 1.0e-4);
    let banded = band(strength + (seed.z - 0.5) * 0.3);
    let level = mix(strength, banded, settings.light.y * coverage);

    let lit = mix(settings.shadow_tint.rgb, settings.light_tint.rgb * hue, level);
    let tint = tint_data.color * in.tint;
    return vec4<f32>(albedo * tint.rgb * lit, pixel_sample.a * tint.a);
}
