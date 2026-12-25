use crate::{Colour, Picture};
use design_core::rng::Rng;

/// The colour a cover gives the ground under it, seen from above: what is left of it from far off.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stain {
    /// Its alpha is how far the ground takes the colour. Its left top corner is at `min`; x runs across and z down.
    pub picture: Picture,
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Stain {
    /// The stained ground as a solid picture, for ground of one colour.
    pub fn over(&self, ground: Colour) -> Picture {
        let mut out = self.picture.clone();
        for p in out.rgba.as_chunks_mut::<4>().0 {
            let own = Colour::new(p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
            let [r, g, b] = ground.mix(own, p[3] as f32 / 255.0).bytes();
            *p = [r, g, b, 255];
        }
        out
    }

    /// The stain with every pixel there or not, by chance as its alpha says: for a sheet laid over ground of any colour.
    pub fn cut_out(&self) -> Picture {
        let mut out = self.picture.clone();
        for (i, p) in out.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            p[3] = if Rng::new(&[0x57a1, i as u64]).unit() * 254.0 < p[3] as f32 - 1.0 { 255 } else { 0 };
        }
        out
    }
}
