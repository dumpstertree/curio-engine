use crate::{Colour, CoverFile, CoverOptions, PartFile, Setting};

/// A layer's colours, by column, shade and how far from root to tip.
pub struct Look {
    pub pairs: Vec<[Colour; 2]>,
    pub vary: f32,
    pub under_dark: f32,
    pub glow: f32,
    pub ground: Option<(Colour, f32)>,
    pub tints: Vec<(Colour, f32)>,
}

impl Look {
    pub fn new(file: &CoverFile, layer: &PartFile, options: &CoverOptions, soil: Option<Colour>) -> Look {
        let colour = |x: Setting| if let Setting::Colour(x) = x { x } else { None };
        Look {
            pairs: match layer.get("colours") {
                Setting::Pairs(x) if !x.is_empty() => x,
                _ => vec![[Colour::new(0.5, 0.5, 0.5); 2]],
            },
            vary: layer.number("vary"),
            under_dark: layer.number("under_dark"),
            glow: layer.number("glow_through"),
            ground: soil
                .or(colour(file.get("ground_colour")))
                .map(|x| (x, layer.number("ground_blend"))),
            tints: colour(layer.get("tint"))
                .map(|x| (x, layer.number("tint_amount")))
                .into_iter()
                .chain(options.tint)
                .collect(),
        }
    }

    /// `hue` and `shade` go from 0 to 1.
    pub fn at(&self, hue: f32, shade: f32, t: f32) -> Colour {
        let last = (self.pairs.len() - 1) as f32;
        let low = (hue * last).floor().min(last);
        let (a, b) = (self.pairs[low as usize], self.pairs[(low + 1.0).min(last) as usize]);
        let own = |pair: [Colour; 2]| pair[0].mix(pair[1], t);
        self.finish(own(a).mix(own(b), hue * last - low), shade, t)
    }

    /// What becomes of a colour `t` of the way up: darker at the root, paler at the tip, and tinted.
    pub fn finish(&self, colour: Colour, shade: f32, t: f32) -> Colour {
        let dark = 1.0 - self.under_dark * (1.0 - t).powi(2);
        let light = 1.0 + self.glow * 0.5 * t * t;
        let mut out = colour.shade((1.0 + self.vary * (shade * 2.0 - 1.0)) * dark * light);
        for (tint, amount) in &self.tints {
            out = out.mix(*tint, *amount);
        }
        if let Some((ground, blend)) = self.ground
            && t < blend
        {
            out = ground.mix(out, t / blend);
        }
        out
    }
}
