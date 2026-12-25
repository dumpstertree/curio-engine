use crate::{Built, BuiltLevel, Palette, PileFile, PileOptions, build_with};
use design_core::maths::V3;

/// Many piles built into one mesh and one picture, so a stretch of ground full of them is a single draw.
#[derive(Debug, Clone, Default)]
pub struct PileGroup {
    pub palette: Palette,
    levels: Vec<BuiltLevel>,
    placed: u32,
}

impl PileGroup {
    /// Builds a pile and adds it at `position`, turned `degrees` round the upright. What comes back has its measurements
    /// and pieces, in its own space.
    pub fn add(&mut self, pile: &PileFile, options: &PileOptions, position: V3, degrees: f32) -> Built {
        let built = build_with(pile, options, &mut self.palette);
        // each level holds every pile so far: one with fewer levels stays at its last
        while self.levels.len() < built.levels.len() {
            self.levels
                .push(self.levels.last().cloned().unwrap_or_default());
        }
        for (i, level) in self.levels.iter_mut().enumerate() {
            let Some(from) = built.levels.get(i).or(built.levels.last()) else { continue };
            level.mesh.merge(&from.mesh, position, degrees, self.placed);
            level.pieces += from.pieces;
            level.from = level.from.max(from.from);
            level.casts_shadows |= from.casts_shadows;
        }
        self.placed += built.placed.len() as u32;
        built
    }

    /// The merged piles, ready to draw as one: levels, picture and size.
    pub fn finish(self) -> Built {
        let mut out = Built {
            levels: self.levels,
            picture: self.palette.picture,
            scale: 1.0,
            ..Default::default()
        };
        let vertices = out
            .levels
            .first()
            .map(|x| x.mesh.vertices.as_slice())
            .unwrap_or_default();
        if !vertices.is_empty() {
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            for v in vertices {
                for i in 0..3 {
                    low[i] = low[i].min(v.position[i]);
                    high[i] = high[i].max(v.position[i]);
                }
            }
            (out.low, out.high) = (low, high);
        }
        out
    }
}
