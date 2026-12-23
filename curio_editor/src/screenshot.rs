use crate::fs_ops;
use crate::runner::capture::Frame;
use std::path::Path;

const FOLDER: &str = "screenshots";

/// Saves the frame as a PNG in the project's screenshots folder. Returns the file's path from the project's folder.
pub fn save(project: &str, mut frame: Frame) -> Result<String, String> {
    make_opaque(&mut frame);
    let folder = format!("{}/{FOLDER}", project.trim_end_matches('/'));
    std::fs::create_dir_all(&folder).map_err(|e| format!("{folder}: {e}"))?;
    let name = chrono::Local::now()
        .format("%Y-%m-%d_%H-%M-%S.png")
        .to_string();
    let path = fs_ops::resolve_conflict(&folder, &name);
    image::save_buffer(&path, &frame.rgba, frame.width, frame.height, image::ColorType::Rgba8).map_err(|e| format!("{path}: {e}"))?;
    let file = Path::new(&path).file_name().unwrap_or_default();
    Ok(format!("{FOLDER}/{}", file.to_string_lossy()))
}

/// The screen ignores the frame's alpha, which games leave at whatever they drew last; a picture file would not.
pub fn make_opaque(frame: &mut Frame) {
    for pixel in frame.rgba.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
}
