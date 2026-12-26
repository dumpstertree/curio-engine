//! How each layer of a plant takes light and wind.
use crate::{Foliage, LayerFile, PlantFile, Setting};

// a stem is round, so less light has to be helped round it
const BARK_WRAP: f32 = 0.2;

/// The bark's, which every stem of the plant shares.
pub fn bark(plant: &PlantFile) -> Foliage {
    Foliage {
        through: 0.0,
        wrap: BARK_WRAP,
        sheen: plant.number("bark.sheen"),
        // a stem is closed, and what is left open is in the ground
        two_sided: false,
        ..shared(plant)
    }
}

/// The leaves', blades' or petals' of a layer, on a plant grown at `scale`.
pub fn leaves(plant: &PlantFile, layer: &LayerFile, scale: f32) -> Foliage {
    // both sides of crossed cards are seen from anywhere
    let crossed = layer.text("form") == "cross";
    let own = Foliage::default();
    Foliage {
        through: layer.number("through"),
        through_tint: match layer.get("through_tint") {
            Setting::Colour(Some(x)) => x,
            _ => own.through_tint,
        },
        wrap: layer.number("wrap"),
        sheen: layer.number("sheen"),
        inner_dark: layer.number("inner_dark"),
        shade_from: layer.number("shade_from") * scale,
        soft_normals: plant.number("leaf.soft_light"),
        two_sided: layer.toggle("two_sided") || crossed,
        ..shared(plant)
    }
}

// what has to be the same for the whole plant, or its leaves would leave its twigs
fn shared(plant: &PlantFile) -> Foliage {
    Foliage {
        variation: plant.number("variation"),
        variation_size: plant.number("variation_size"),
        wind: plant.number("wind"),
        stiffness: plant.number("stiff"),
        ..Default::default()
    }
}
