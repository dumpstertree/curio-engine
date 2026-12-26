/// What a `Sprite` is drawn as.
#[derive(Debug, Clone, PartialEq)]
pub enum SpriteForm {
    /// A leaf of an outline, or of a picture's name.
    Leaf { outline: String, widest: f32, fold: f32, curl: f32 },
    /// Cards or a shell picturing many leaves: `form` as in the file.
    Cluster {
        form: String,
        cards: usize,
        bulge: f32,
        trim: f32,
        picture: String,
        leaves: usize,
        contrast: f32,
        pixels: usize,
    },
    /// A flower, fruit, cone, bell or catkin: `form` as in the file.
    Bloom { form: String, petals: usize, petal_wide: f32, cup: f32, heart: [crate::Colour; 2] },
}
