// Leaves, blades and bark: thin, seen from both sides, let light through and sway. Joined after lit_common.wgsl and wind.wgsl.
const LAYERS: u32 = 32u;

// One of the material's VegetationSettings, as VegetationSettings::uniform lays it out.
struct VegetationLayer {
    through_tint: vec3<f32>,
    through: f32,
    wrap: f32,
    sheen: f32,
    inner_dark: f32,
    variation: f32,
    // patches to a metre
    variation_scale: f32,
    wind: f32,
    stiffness: f32,
    soft_normals: f32,
    // 1 where nothing shows from behind
    one_sided: f32,
    // metres toward a light within which nothing shades it
    shade_from: f32,
}
@group(0) @binding(3)
var<uniform> layers: array<VegetationLayer, LAYERS>;

struct VSOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) world_pos: vec3<f32>,
    @location(3) shadow_pos: vec4<f32>,
    @location(4) tint: vec4<f32>,
    // where it is in still air, which is where it is in the shadow maps
    @location(5) rest_pos: vec3<f32>,
    // how deep inside it is, and where between two colours the patch it stands in is
    @location(6) inner_patch: vec2<f32>,
    @location(7) @interpolate(flat) layer: u32,
    @location(8) @interpolate(flat) fade: f32,
}

// The layout is VegetationVertex's: colour is lean, branch and flutter in 12 bits each, phase, inner and layer in 8 bits
// each, and the root's height; the second uv is the root's x and z.
@vertex
fn vs_main(model: VertexInput, instance: InstanceInput, @location(10) fade: f32) -> VSOut {
    let model_matrix = mat4x4<f32>(instance.model_matrix_0, instance.model_matrix_1, instance.model_matrix_2, instance.model_matrix_3);
    let rest = (model_matrix * vec4<f32>(model.position, 1.0)).xyz;
    let motion = u32(max(model.color.y, 0.0));
    let marks = u32(max(model.color.z, 0.0));
    let index = min((marks >> 16u) & 255u, LAYERS - 1u);

    var s: Sway;
    s.lean = model.color.x;
    s.branch = f32(motion & 4095u) / 4095.0;
    s.flutter = f32((motion >> 12u) & 4095u) / 4095.0 * length(model_matrix[1].xyz);
    s.phase = f32(marks & 255u) / 255.0;
    s.root = (model_matrix * vec4<f32>(model.uv1.x, model.color.w, model.uv1.y, 1.0)).xyz;
    s.stiffness = layers[index].stiffness;
    s.amount = layers[index].wind;
    let normal = normalize(mat3x3<f32>(model_matrix[0].xyz, model_matrix[1].xyz, model_matrix[2].xyz) * model.normal);
    let swayed = sway(rest, normal, s);

    var out: VSOut;
    out.clip_position = camera.view_proj * vec4<f32>(curve_world(swayed.position), 1.0);
    out.tex_coords = model.uv0;
    out.normal = swayed.normal;
    out.world_pos = swayed.position;
    out.shadow_pos = shadow_camera.light_view_proj * vec4<f32>(rest, 1.0);
    out.tint = instance.tint;
    out.rest_pos = rest;
    out.inner_patch = vec2<f32>(f32((marks >> 8u) & 255u) / 255.0, 0.0);
    if (layers[index].variation > 0.0) {
        let place = rest.xz * layers[index].variation_scale;
        out.inner_patch.y = (smooth_noise(place) * 0.7 + smooth_noise(place * 2.7) * 0.3) * 2.0 - 1.0;
    }
    out.layer = index;
    out.fade = fade;
    return out;
}

// 0 to 1 in an even pattern over each 4 by 4 pixels
fn dither(pixel: vec2<f32>) -> f32 {
    let p = vec2<u32>(pixel) & vec2<u32>(3u);
    let x = p.x ^ p.y;
    let value = ((x & 1u) << 3u) | ((p.y & 1u) << 2u) | (x & 2u) | ((p.y & 2u) >> 1u);
    return (f32(value) + 0.5) / 16.0;
}

@fragment
fn fs_main(in: VSOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let tex_sample = textureSample(t_diffuse, s_diffuse, in.tex_coords);
    let layer = layers[in.layer];
    // looked up as if it stood that much nearer the sun, whose map's depth runs straight away from it
    let deep_axis = vec3<f32>(shadow_camera.light_view_proj[0].z, shadow_camera.light_view_proj[1].z, shadow_camera.light_view_proj[2].z);
    let sun_reaches = compute_shadow_factor(in.shadow_pos - vec4<f32>(0.0, 0.0, layer.shade_from * length(deep_axis), 0.0));
    let face = cross(dpdx(in.world_pos), dpdy(in.world_pos));
    // a level fading in takes the pixels the one fading out leaves: from 0 up, or from -1 for the others
    let grain = dither(in.clip_position.xy);
    let faded = select(grain < 1.0 + in.fade, grain >= in.fade, in.fade >= 0.0);
    if (tex_sample.a < 0.5 || (!front && layer.one_sided > 0.5) || faded) {
        discard;
    }

    let V = normalize(camera.view_pos.xyz - in.world_pos);
    // the way the triangle itself faces, on the viewer's side of it
    let face_size = dot(face, face);
    var G = select(V, face * inverseSqrt(max(face_size, 1e-30)), face_size > 1e-30);
    G = select(G, -G, dot(G, V) < 0.0);
    var N = normalize(in.normal);
    let away = dot(N, G);
    if (!front && away < 0.0) {
        // Mirrored in the leaf, which turns a leaf's own normal right round and leaves alone what a soft one has along
        // the leaf. A soft normal stands for the whole crown, so the softer it is the more of it stays as it was.
        N = normalize(mix(N - 2.0 * away * G, N, layer.soft_normals) + G * 1e-3);
    }

    let tint = tint_data.color * in.tint;
    let patch_colour = 1.0 + layer.variation * in.inner_patch.y * vec3<f32>(0.45, 0.22, 0.1);
    let albedo = tex_sample.rgb * tint.rgb * patch_colour;
    // a little of the shade other leaves throw is light that came through them
    let sun_kept = mix(1.0, sun_reaches, SHADOW_STRENGTH * (1.0 - 0.3 * layer.through));
    let spread = 1.0 / ((1.0 + layer.wrap) * (1.0 + layer.wrap));

    var on = light_buffer.ambient.rgb * light_buffer.ambient.a * (1.0 - layer.inner_dark * in.inner_patch.x);
    var through = vec3<f32>(0.0);
    var sheen = vec3<f32>(0.0);
    for (var i = 0u; i < light_buffer.count; i = i + 1u) {
        let light = light_at(i, in.world_pos);
        if (!light.reaches) {
            continue;
        }
        let turned_to = dot(N, light.L);
        let face_to = dot(G, light.L);
        // all of the shadow for what comes through, which must not glow in shade, and what is kept of it for the rest
        var reaches = sun_reaches;
        var kept = sun_kept;
        if (!light.sun) {
            let point = light_buffer.lights[i];
            reaches = 1.0;
            if (point.params.y >= 0.0) {
                // moved from where it rests and not along light.L, which sways, or its shadows would crawl
                let to_light = point.position.xyz - in.rest_pos;
                let clear_of = in.rest_pos + to_light * min(layer.shade_from / max(length(to_light), 1e-4), 0.9);
                // pushed toward the light and not along the normal, or a thin leaf lit from behind would shade itself
                reaches = point_shadow_pushed(point, clear_of, light.L, max(abs(face_to), 0.3));
            }
            kept = reaches;
        }
        // spread so that a ball takes in as much light as it does unwrapped
        on += light.radiance * max(turned_to + layer.wrap, 0.0) * spread * kept;
        if (layer.through > 0.0) {
            // strongest looking toward the light, through a face it is behind
            let toward = pow(saturate(-dot(V, light.L)), 4.0) * smoothstep(-0.1, 0.4, -face_to);
            through += light.radiance * (0.8 * max(-turned_to, 0.0) + 1.5 * toward) * reaches;
        }
        if (layer.sheen > 0.0) {
            let shine = pow(max(dot(N, normalize(light.L + V)), 0.0), 10.0) * smoothstep(0.0, 0.3, turned_to) * smoothstep(0.0, 0.1, face_to);
            sheen += light.radiance * shine * kept;
        }
    }
    // light that has gone through a leaf has more of its colour than what comes off it
    let deep = mix(vec3<f32>(1.0), albedo / max(max(albedo.r, max(albedo.g, albedo.b)), 1e-4), 0.5);
    let colour = albedo * (on + through * layer.through * layer.through_tint * deep) + sheen * layer.sheen * 0.35;
    return vec4<f32>(colour, tex_sample.a * tint.a);
}
