// Shared by fog and fog scattering, so both find the same fog at each pixel.

// the scene depth at uv, nearest texel
fn fog_load_depth(depth_tex: texture_depth_2d, uv: vec2<f32>) -> f32 {
    let dims = vec2<i32>(textureDimensions(depth_tex));
    let coord = clamp(vec2<i32>(uv * vec2<f32>(dims)), vec2<i32>(0, 0), dims - vec2<i32>(1, 1));
    return textureLoad(depth_tex, coord, 0);
}

// wgpu depth is 0..1 (OPENGL_TO_WGPU_MATRIX), not -1..1
fn fog_linear_depth(depth: f32, near: f32, far: f32) -> f32 {
    return near * far / (far - depth * (far - near));
}

// 0 at start, 1 at end; max() keeps an end at or before start a hard step instead of a divide by zero
fn fog_ramp(distance: f32, start: f32, end: f32) -> f32 {
    return clamp((distance - start) / max(end - start, 1e-4), 0.0, 1.0);
}
