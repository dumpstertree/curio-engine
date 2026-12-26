use crate::Colour;

/// How a layer takes light and wind when it is drawn, as plain data: the fields plants and covers share.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Foliage {
    pub through: f32,
    pub through_tint: Colour,
    pub wrap: f32,
    pub sheen: f32,
    pub inner_dark: f32,
    /// Metres toward the light within which nothing shades it.
    pub shade_from: f32,
    pub variation: f32,
    pub variation_size: f32,
    pub wind: f32,
    pub stiffness: f32,
    /// How far its normals stand for the whole crown or the ground and not for it alone.
    pub soft_normals: f32,
    pub two_sided: bool,
}

impl Default for Foliage {
    fn default() -> Foliage {
        Foliage {
            through: 0.5,
            through_tint: Colour::new(1.0, 1.0, 1.0),
            wrap: 0.4,
            sheen: 0.0,
            inner_dark: 0.5,
            shade_from: 0.0,
            variation: 0.0,
            variation_size: 6.0,
            wind: 1.0,
            stiffness: 0.5,
            soft_normals: 0.0,
            two_sided: true,
        }
    }
}
