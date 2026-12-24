use image::{imageops, DynamicImage, ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;
use std::path::Path;

const SIZE: u32 = 256;

/// The game's icon as a square png: the picture in `file`, or a plain gem without one.
pub fn icon(file: Option<&Path>) -> Result<Vec<u8>, String> {
    let square = match file {
        Some(file) => {
            let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
            let picture = image::load_from_memory(&bytes).map_err(|e| format!("{} is not a png or jpeg: {e}", file.display()))?;
            let picture = picture
                .resize(SIZE, SIZE, imageops::FilterType::Lanczos3)
                .to_rgba8();
            let mut square = RgbaImage::new(SIZE, SIZE);
            let (x, y) = ((SIZE - picture.width()) / 2, (SIZE - picture.height()) / 2);
            imageops::overlay(&mut square, &picture, x.into(), y.into());
            square
        }
        None => RgbaImage::from_fn(SIZE, SIZE, gem),
    };
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(square)
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

fn gem(x: u32, y: u32) -> Rgba<u8> {
    let half = SIZE as f32 / 2.0;
    let (x, y) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
    let edge = 112.0 - (x.abs() + y.abs());
    if edge < 0.0 {
        return Rgba([0, 0, 0, (255.0 * (1.0 + edge).max(0.0)) as u8]);
    }
    if edge < 10.0 {
        return Rgba([13, 11, 14, 255]);
    }
    // four facets, lit from the top left
    match (x < 0.0, y < 0.0) {
        (true, true) => Rgba([255, 190, 220, 255]),
        (false, true) => Rgba([244, 143, 190, 255]),
        (true, false) => Rgba([222, 106, 160, 255]),
        (false, false) => Rgba([176, 72, 122, 255]),
    }
}
