use crate::Colour;

pub fn to_linear(x: f32) -> f32 {
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

pub fn from_linear(x: f32) -> f32 {
    if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

/// Colours weighed together, as light adds up.
#[derive(Default)]
pub struct Mean {
    sum: [f32; 3],
    weight: f32,
}

impl Mean {
    pub fn add(&mut self, colour: Colour, weight: f32) {
        (0..3).for_each(|i| self.sum[i] += to_linear(colour.rgb[i]) * weight);
        self.weight += weight;
    }

    pub fn get(&self) -> [f32; 3] {
        self.sum.map(|x| x / self.weight.max(1e-6))
    }
}
