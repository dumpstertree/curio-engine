use crate::{Colour, SurfaceFile};

/// The colours of the base and the pieces, read from the file once.
#[derive(Debug, Clone)]
pub struct PatternLook {
    pub base: Vec<Colour>,
    pub base_size: f32,
    pub grit: f32,
    pub colours: Vec<Colour>,
    pub chequer: bool,
    pub vary: f32,
    pub joint: Colour,
    pub veins: f32,
    pub vein: Colour,
    pub grain: f32,
    pub edge: f32,
    pub border: f32,
    pub border_colour: Colour,
    pub rivets: f32,
}

impl PatternLook {
    pub fn new(file: &SurfaceFile) -> PatternLook {
        let (base, pattern) = (&file.base, &file.pattern);
        PatternLook {
            base: base.colours("colours"),
            base_size: base.number("size").max(0.05),
            grit: base.number("grit"),
            colours: pattern.colours("colours"),
            chequer: pattern.get("chequer").toggle(),
            vary: pattern.number("vary"),
            joint: pattern.colour("joint"),
            veins: pattern.number("veins"),
            vein: pattern.colour("vein"),
            grain: pattern.number("grain"),
            edge: pattern.number("edge"),
            border: pattern.number("border"),
            border_colour: pattern.colour("border_colour"),
            rivets: pattern.number("rivets"),
        }
    }
}
