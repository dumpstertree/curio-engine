// The scene's wind (SysRecordWind) and how things sway in it. Joined after lit_common.wgsl.
// SWAY_* limits are repeated in vegetation_vertex.rs, which works out how far culling has to allow for them.
const SWAY_LEAN: f32 = 0.7;
const SWAY_LEAN_MOST: f32 = 0.6;
const SWAY_BRANCH: f32 = 0.08;
const SWAY_FLUTTER: f32 = 0.25;
const TURN: f32 = 6.2831853;

struct Sway {
    // from 0 to 1: how far it leans with its whole, and how far its branch swings
    lean: f32,
    branch: f32,
    // metres it trembles by, before the wind's strength
    flutter: f32,
    // from 0 to 1, shared by everything on one branch
    phase: f32,
    // where it is rooted in the world
    root: vec3<f32>,
    stiffness: f32,
    // scales the scene's wind
    amount: f32,
}

struct Swayed {
    position: vec3<f32>,
    normal: vec3<f32>,
}

// 0 to 1 for each square; the squares repeat every 1024, as the wind's travel does
fn square_hash(square: vec2<i32>) -> f32 {
    let c = vec2<u32>(square & vec2<i32>(1023));
    var h = c.x * 374761393u + c.y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 0xffffu) / 65535.0;
}

fn smooth_noise(p: vec2<f32>) -> f32 {
    let square = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(square_hash(square), square_hash(square + vec2<i32>(1, 0)), s.x);
    let high = mix(square_hash(square + vec2<i32>(0, 1)), square_hash(square + vec2<i32>(1, 1)), s.x);
    return mix(low, high, s.y);
}

// The wind's push at a place: 1 as it blows on the whole, less between gusts and more in one.
fn gust_at(place: vec2<f32>, stiffness: f32) -> f32 {
    let way = camera.wind.xy;
    // what is stiff answers a gust once it has gone some way past
    let p = place * camera.gust.z - camera.gust.xy - way * 0.2 * stiffness;
    // smeared across the wind, so gusts come as bands
    let across = vec2<f32>(-way.y, way.x) * 0.45;
    let band = 0.5 * (smooth_noise(p + across) + smooth_noise(p - across));
    let g = smoothstep(0.2, 0.8, band * 0.8 + smooth_noise(p * 3.0) * 0.2);
    return mix(1.0, 2.0 * g, camera.gust.w);
}

// sin(x) / x, for the square of x: how much shorter than an arc its chord is
fn chord(xx: f32) -> f32 {
    return 1.0 - xx / 6.0 * (1.0 - xx / 20.0 * (1.0 - xx / 42.0));
}

fn sway(position: vec3<f32>, normal: vec3<f32>, s: Sway) -> Swayed {
    let strength = camera.wind.z * s.amount;
    if (strength <= 0.0 || (s.lean <= 0.0 && s.branch <= 0.0 && s.flutter <= 0.0)) {
        return Swayed(position, normal);
    }
    let way = vec3<f32>(camera.wind.x, 0.0, camera.wind.y);
    let side = vec3<f32>(way.z, 0.0, -way.x);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    // every rate below is a whole number of hundredths, so the clock can start over every 200 pi seconds unseen
    let time = camera.wind.w;
    let pace = round((1.3 - 0.6 * s.stiffness) * 10.0) * 0.1;
    let push = strength * (1.0 - 0.8 * s.stiffness) * gust_at(s.root.xz, s.stiffness);

    // The whole of it leans in an arc about its root. A place part of the way up an arc is seen from the root along a
    // chord, which turns by half as much as the arc does there and grows shorter, so the arc's own length is kept.
    let from_root = position - s.root;
    let rock = 1.0 + 0.2 * sin(time * 1.7 * pace + dot(s.root.xz, vec2<f32>(0.9, 1.3)));
    let angle = min(push * rock * SWAY_LEAN, SWAY_LEAN_MOST) * s.lean;
    let rise = max(from_root.y, 1e-4);
    let along = clamp(atan2(dot(from_root, way), rise), -1.2, 1.2);
    let aside = clamp(atan2(dot(from_root, side), rise), -1.2, 1.2);
    let shorter = chord((along + angle) * (along + angle) + aside * aside) / chord(along * along + aside * aside);
    var bent = turned(from_root, side, angle) * shorter;

    let gentle = min(push, 1.0);
    let reach = length(from_root);
    // A branch swings up and down and round the trunk, both across it, so it does not stretch; one that stands over
    // the root swings with the wind instead.
    let beat = time * pace;
    if (s.branch > 0.0) {
        let flat_reach = length(from_root.xz);
        let out = from_root.xz / (flat_reach + 0.15 * reach + 1e-4);
        let first = sin(beat * 2.3 + s.phase * TURN);
        let second = sin(beat * 1.9 + s.phase * 11.0 + 1.3);
        bent += (up * first * length(out) + (vec3<f32>(-out.y, 0.0, out.x) + way * (1.0 - length(out))) * second * 0.7) * s.branch * gentle * SWAY_BRANCH * reach;
    }

    // each leaf trembles across the way it stands
    if (s.flutter > 0.0) {
        let tremble = sin(beat * 7.0 + s.phase * TURN + dot(position, vec3<f32>(5.0, 4.0, 6.0)));
        let stands = from_root / max(reach, 1e-4);
        let across = side * 0.8 + up * 0.6;
        bent += (across - stands * dot(across, stands)) * tremble * s.flutter * gentle * SWAY_FLUTTER;
    }

    return Swayed(s.root + bent, turned(normal, side, 2.0 * angle));
}

// `v` turned about `axis`, a unit vector
fn turned(v: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    return v * c + cross(axis, v) * sin(angle) + axis * dot(axis, v) * (1.0 - c);
}
