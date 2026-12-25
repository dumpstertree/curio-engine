/// An sRGB colour, written in a file as six hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Colour {
    pub rgb: [f32; 3],
}

impl Colour {
    pub fn new(r: f32, g: f32, b: f32) -> Colour {
        Colour { rgb: [r, g, b] }
    }

    pub fn parse(text: &str) -> Option<Colour> {
        let hex = text.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let channel = |i: usize| {
            u8::from_str_radix(&hex[i..i + 2], 16)
                .ok()
                .map(|x| x as f32 / 255.0)
        };
        Some(Colour::new(channel(0)?, channel(2)?, channel(4)?))
    }

    pub fn hex(&self) -> String {
        let [r, g, b] = self.bytes();
        format!("{r:02x}{g:02x}{b:02x}")
    }

    #[inline]
    pub fn bytes(&self) -> [u8; 3] {
        self.rgb.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    #[inline]
    pub fn mix(&self, other: Colour, t: f32) -> Colour {
        let t = t.clamp(0.0, 1.0);
        Colour {
            rgb: [0, 1, 2].map(|i| self.rgb[i] + (other.rgb[i] - self.rgb[i]) * t),
        }
    }

    #[inline]
    pub fn shade(&self, by: f32) -> Colour {
        Colour { rgb: self.rgb.map(|x| (x * by).clamp(0.0, 1.0)) }
    }

    /// Greyer and browner, for a dry or unhealthy leaf.
    pub fn dry(&self, by: f32) -> Colour {
        self.mix(Colour::new(0.55, 0.45, 0.25), by)
    }
}
