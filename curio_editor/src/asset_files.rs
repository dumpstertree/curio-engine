//! Asset file helpers that need nothing else of the editor.
use std::path::Path;

pub fn file_ext(name: &str) -> String {
    match name.rfind('.') {
        Some(i) => name[i..].to_lowercase(),
        None => String::new(),
    }
}

/// Tries `dir/name`, then `dir/name_1`, `dir/name_2`, ... until a path that
/// doesn't exist (as file or dir) is found. Port of `resolveConflict` from
/// `AssetFileTree.tsx`.
pub fn resolve_conflict(dir: &str, name: &str) -> String {
    let ext = file_ext(name);
    let base = if ext.is_empty() { name.to_string() } else { name[..name.len() - ext.len()].to_string() };
    let mut i = 1;
    let mut candidate = format!("{dir}/{name}");
    while Path::new(&candidate).exists() {
        candidate = format!("{dir}/{base}_{i}{ext}");
        i += 1;
    }
    candidate
}

/// An image as the RGBA8 PNG with power-of-two sides that `TextureAsset` loads, stretched to fit.
pub fn texture_png(image: &[u8]) -> Result<Vec<u8>, String> {
    let decoded = image::load_from_memory(image).map_err(|e| format!("not a decodable image: {e}"))?;
    let width = decoded.width().max(1).next_power_of_two();
    let height = decoded.height().max(1).next_power_of_two();
    let rgba = image::imageops::resize(&decoded.to_rgba8(), width, height, image::imageops::FilterType::Triangle);
    let mut png = std::io::Cursor::new(Vec::new());
    rgba.write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| format!("could not encode the image: {e}"))?;
    Ok(png.into_inner())
}
