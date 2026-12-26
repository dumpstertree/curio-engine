use curio_core::Color;

/// How one layer of a vegetation material takes light and wind. A material holds up to `MAX_LAYERS` of them, and each vertex says
/// which is its own (`VegetationVertex::layer`), so bark and every kind of leaf can be one mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VegetationSettings {
    /// How much light passes through, from 0 to 1; 0 for bark.
    pub through: f32,
    /// Tints that light, over the leaf's own colour.
    pub through_tint: Color,
    /// How far light wraps round, from 0 to 1; 0 is as the lit shader has it.
    pub wrap: f32,
    /// A soft highlight, from 0 to 1, for waxy or wet leaves.
    pub sheen: f32,
    /// How strongly `VegetationVertex::inner` darkens the ambient light, from 0 to 1.
    pub inner_dark: f32,
    /// Metres toward the light within which nothing shades it, so a crown throws no shadows on its own leaves; 0 has it all.
    pub shade_from: f32,
    /// How far its colour drifts across the world, from 0 to 1.
    pub variation: f32,
    /// How wide the patches of that drift are, in metres.
    pub variation_size: f32,
    /// Scales the scene's wind (`SysRecordWind`), from 0 to 2.
    pub wind: f32,
    /// How hard it is to move, from 0 to 1: what is stiff answers less and slower.
    pub stiffness: f32,
    /// How far its normals stand for a whole crown or the ground and not for the leaf itself, from 0 to 1. A back face
    /// turns its normal to the viewer, and the softer the normals the less.
    pub soft_normals: f32,
    /// Off shows nothing from behind.
    pub two_sided: bool,
}

impl Default for VegetationSettings {
    fn default() -> VegetationSettings {
        VegetationSettings {
            through: 0.5,
            through_tint: Color::white(),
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

impl VegetationSettings {
    /// The most a material holds; `vegetation.wgsl` has room for as many.
    pub const MAX_LAYERS: usize = 32;

    /// No light through, no wrap, no drift and no wind: a front face is as the lit shader has it, without its highlight.
    pub fn plain() -> VegetationSettings {
        VegetationSettings {
            through: 0.0,
            wrap: 0.0,
            inner_dark: 0.0,
            wind: 0.0,
            ..Default::default()
        }
    }

    /// What the shader reads, put within range: `VegetationLayer` in `vegetation.wgsl`.
    pub fn uniform(&self) -> [[f32; 4]; 4] {
        let share = |x: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        let tint = self.through_tint;
        let size = if self.variation_size.is_finite() { self.variation_size.max(0.01) } else { 6.0 };
        [
            [tint.as_r_01(), tint.as_g_01(), tint.as_b_01(), share(self.through)],
            [share(self.wrap), share(self.sheen), share(self.inner_dark), share(self.variation)],
            [1.0 / size, share(self.wind * 0.5) * 2.0, share(self.stiffness), share(self.soft_normals)],
            [if self.two_sided { 0.0 } else { 1.0 }, if self.shade_from.is_finite() { self.shade_from.max(0.0) } else { 0.0 }, 0.0, 0.0],
        ]
    }

    /// `uniform` of each of `layers`, filled up to `MAX_LAYERS` with the last.
    pub fn uniforms(layers: &[VegetationSettings]) -> Vec<[[f32; 4]; 4]> {
        let last = layers.last().copied().unwrap_or_default();
        (0..Self::MAX_LAYERS)
            .map(|i| layers.get(i).unwrap_or(&last).uniform())
            .collect()
    }

    /// The place of `settings` in `layers`, put there if it is not. Once there is no more room it takes the last place.
    pub fn slot(layers: &mut Vec<VegetationSettings>, settings: VegetationSettings) -> u8 {
        let found = layers.iter().position(|x| *x == settings);
        let slot = found.unwrap_or_else(|| {
            if layers.len() < Self::MAX_LAYERS {
                layers.push(settings);
            }
            layers.len() - 1
        });
        slot as u8
    }
}
