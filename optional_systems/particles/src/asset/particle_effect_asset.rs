use crate::{ParticleBillboard, ParticleBlend, ParticleBurst, ParticleColorKey, ParticleCurveKey, ParticleShape, ParticleSheet, ParticleSpace};
use curio_core::{AssetCommon, Services, Severity};
use serde::{Deserialize, Serialize};

/// A `.particles` YAML file: how an effect emits, moves, colours and draws its particles. Every field is optional.
/// Ranges are `[min, max]`, rolled once per particle; angles are in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ParticleEffectAsset {
    /// Seconds in one cycle. A one-shot effect stops emitting after one cycle; a looping one starts the next.
    pub duration: f32,
    pub looping: bool,
    /// Particles emitted per second.
    pub rate: f32,
    pub bursts: Vec<ParticleBurst>,
    /// Live particles this effect may have at once; emitting stops at the cap.
    pub max_particles: u32,
    pub space: ParticleSpace,
    /// A looping effect starts as if it had already run one full cycle.
    pub prewarm: bool,
    pub shape: ParticleShape,
    /// Seconds each particle lives.
    pub lifetime: [f32; 2],
    /// Starting speed along the shape's direction, in units per second.
    pub speed: [f32; 2],
    pub size: [f32; 2],
    pub rotation: [f32; 2],
    /// Degrees per second.
    pub spin: [f32; 2],
    pub gravity: [f32; 3],
    /// Fraction of velocity lost per second.
    pub drag: f32,
    /// Colour over life; empty is white throughout. Multiplied by the effect's tint.
    pub color: Vec<ParticleColorKey>,
    /// Size multiplier over life; empty is 1 throughout.
    pub size_over_life: Vec<ParticleCurveKey>,
    /// Uid of a texture; `None` draws a soft round dot.
    pub texture: Option<i16>,
    pub blend: ParticleBlend,
    pub billboard: ParticleBillboard,
    /// With `billboard: velocity`, extra length per unit of speed.
    pub stretch: f32,
    pub sheet: Option<ParticleSheet>,
}
impl Default for ParticleEffectAsset {
    fn default() -> Self {
        ParticleEffectAsset {
            duration: 5.0,
            looping: false,
            rate: 10.0,
            bursts: Vec::new(),
            max_particles: 1000,
            space: ParticleSpace::World,
            prewarm: false,
            shape: ParticleShape::Point,
            lifetime: [1.0, 1.0],
            speed: [1.0, 1.0],
            size: [0.25, 0.25],
            rotation: [0.0, 0.0],
            spin: [0.0, 0.0],
            gravity: [0.0, 0.0, 0.0],
            drag: 0.0,
            color: Vec::new(),
            size_over_life: Vec::new(),
            texture: None,
            blend: ParticleBlend::Alpha,
            billboard: ParticleBillboard::Camera,
            stretch: 0.1,
            sheet: None,
        }
    }
}
impl ParticleEffectAsset {
    pub fn parse(text: &str) -> Result<ParticleEffectAsset, String> {
        // an empty file is all defaults rather than a YAML null
        if text.trim().is_empty() {
            return Ok(ParticleEffectAsset::default());
        }
        serde_yaml::from_str::<ParticleEffectAsset>(text).map_err(|e| e.to_string())
    }
    /// Emits nothing: what a file that fails to parse loads as.
    pub fn empty() -> ParticleEffectAsset {
        ParticleEffectAsset {
            rate: 0.0,
            max_particles: 0,
            ..ParticleEffectAsset::default()
        }
    }
    /// The longest a particle can live, so the time a stopped effect may take to finish.
    pub fn max_lifetime(&self) -> f32 {
        self.lifetime[0].max(self.lifetime[1]).max(0.0)
    }
    /// The gradient's rgba at `t` (0 to 1), holding the end keys' colours beyond them.
    pub fn color_at(&self, t: f32) -> [f32; 4] {
        let keys = &self.color;
        let Some(first) = keys.first() else { return [1.0; 4] };
        if t <= first.t {
            return first.color;
        }
        for pair in keys.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if t <= b.t {
                let f = if b.t > a.t { (t - a.t) / (b.t - a.t) } else { 1.0 };
                return std::array::from_fn(|i| a.color[i] + (b.color[i] - a.color[i]) * f);
            }
        }
        keys[keys.len() - 1].color
    }
    /// The size curve's value at `t` (0 to 1), holding the end keys' values beyond them.
    pub fn size_at(&self, t: f32) -> f32 {
        let keys = &self.size_over_life;
        let Some(first) = keys.first() else { return 1.0 };
        if t <= first.t {
            return first.value;
        }
        for pair in keys.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if t <= b.t {
                let f = if b.t > a.t { (t - a.t) / (b.t - a.t) } else { 1.0 };
                return a.value + (b.value - a.value) * f;
            }
        }
        keys[keys.len() - 1].value
    }
}
impl AssetCommon<ParticleEffectAsset> for ParticleEffectAsset {
    fn from_bits(bits: &Vec<u8>) -> ParticleEffectAsset {
        let text = String::from_utf8_lossy(bits);
        ParticleEffectAsset::parse(&text).unwrap_or_else(|e| {
            Services::get()
                .logger()
                .log(0, Severity::Error, &format!("particles: bad .particles file, it will emit nothing: {}", e));
            ParticleEffectAsset::empty()
        })
    }
}
