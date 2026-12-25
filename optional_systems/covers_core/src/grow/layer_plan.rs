use crate::ground::land::Land;
use crate::ground::reach::Reach;
use crate::grow::number_plan::NumberPlan;
use crate::grow::source::Source;
use crate::{CoverFile, ElementType, Fix, PartFile, Setting};
use design_core::rng::{Rng, hash};

/// A layer, its names looked up and its fields read, so growing it looks nothing up.
#[derive(Debug, Clone)]
pub struct LayerPlan {
    /// Its place in the file.
    pub index: usize,
    pub id: String,
    pub element: ElementType,
    pub key: u64,
    pub density: NumberPlan,
    pub gaps: f32,
    pub gap_size: f32,
    pub clump: f32,
    pub clump_size: f32,
    pub edge: f32,
    /// The squares near a closed one or a side.
    pub closed: Option<Reach>,
    pub needs: Vec<(Source, [f32; 2])>,
    pub likes: Vec<(Source, [f32; 2])>,
    /// Shapes of the space by their place in it, the distance kept, and the squares near them.
    pub clear: Vec<(usize, f32, Reach)>,
    /// The element's own numbers; which is which is `grower`'s and `Form`'s business.
    pub sizes: [NumberPlan; 4],
    pub flat: f32,
    pub sides: u32,
    pub segments: u32,
    pub taper: f32,
    /// Its models by their place in `CoverOptions::models`, each with how often it is picked.
    pub models: Vec<(usize, f32)>,
    pub colour_by: Option<usize>,
    pub pairs: usize,
    pub lit_as_ground: f32,
    pub stain: f32,
    /// Whether its foot takes the ground's colour.
    pub blends: bool,
    pub stiffness: f32,
    /// The patterns it reads.
    pub reads: Vec<usize>,
    /// The pattern whose way it bends.
    pub way: Option<usize>,
}

impl LayerPlan {
    pub fn new(file: &CoverFile, index: usize, land: &Land, seed: u64, models: &[String], turns: &[bool], fixes: &mut Vec<Fix>) -> Option<LayerPlan> {
        let layer = &file.layers[index];
        let element = layer.element().filter(|_| layer.on)?;
        let number = |name: &str| NumberPlan::new(layer, name, &file.patterns);
        let at = |name: &str| format!("layers/{}/{name}", layer.id);
        let mut sources = |name: &str| -> Vec<(Source, [f32; 2])> {
            let Setting::Spans(list) = layer.get(name) else { return vec![] };
            list.into_iter()
                .filter_map(|(id, span)| {
                    let source = match file.patterns.iter().position(|x| x.id == id) {
                        Some(i) => Source::Pattern(i),
                        None => match land.map(&id) {
                            Some(map) => Source::Map(map),
                            None => {
                                fixes.push(Fix::new(&at(name), format!("neither the file nor the ground has a map or field `{id}`; left out")));
                                return None;
                            }
                        },
                    };
                    Some((source, span))
                })
                .collect()
        };
        let (needs, likes) = (sources("needs"), sources("likes"));
        let edge = layer.number("edge");
        let mut clear = vec![];
        if let (Setting::Weights(list), Some(space)) = (layer.get("clear"), &land.space) {
            for (name, distance) in list {
                match space.shapes.iter().position(|x| x.name == name) {
                    Some(i) => clear.push((i, distance, Reach::of_shape(space, &space.shapes[i], distance + edge))),
                    None => fixes.push(Fix::new(&at("clear"), format!("the space has no shape `{name}`; keeps clear of nothing"))),
                }
            }
        }
        let names = match element {
            ElementType::Strand => ["height", "width", "bend", "curl"],
            ElementType::Card => ["size", "upright", "", ""],
            ElementType::Chip => ["size", "long", "thick", "tilt"],
            ElementType::Model => ["size", "tilt", "", ""],
        };
        let sizes = names.map(|x| if x.is_empty() { NumberPlan::default() } else { number(x) });
        let mut picked = vec![];
        if let (ElementType::Model, Setting::Weights(list)) = (element, layer.get("models")) {
            for (name, weight) in list.into_iter().filter(|x| x.1 > 0.0) {
                match models.iter().position(|x| *x == name) {
                    Some(i) => picked.push((i, weight)),
                    None => fixes.push(Fix::new(&at("models"), format!("there is no model `{name}`; left out"))),
                }
            }
            if picked.is_empty() {
                fixes.push(Fix::new(&at("models"), "names no model that can be read; nothing grows"));
                return None;
            }
        }
        let density = number("density");
        let colour_by = file
            .patterns
            .iter()
            .position(|x| x.id == layer.text("colour_by"));
        let mut reads: Vec<usize> = sizes
            .iter()
            .chain([&density])
            .filter_map(|x| x.by)
            .chain(colour_by)
            .chain(needs.iter().chain(&likes).filter_map(|x| match x.0 {
                Source::Pattern(i) => Some(i),
                Source::Map(_) => None,
            }))
            .collect();
        reads.sort();
        reads.dedup();
        // what bends says which way, else anything it follows that turns
        let bends = if element == ElementType::Strand { sizes[2].by } else { None };
        let way = bends
            .into_iter()
            .chain(sizes.iter().filter_map(|x| x.by))
            .find(|i| turns[*i]);
        Some(LayerPlan {
            index,
            id: layer.id.clone(),
            element,
            key: Rng::new(&[seed, hash(&layer.id), layer.number("reseed") as u64]).next(),
            density,
            gaps: layer.number("gaps"),
            gap_size: layer.number("gap_size"),
            clump: layer.number("clump"),
            clump_size: layer.number("clump_size"),
            edge,
            closed: land.space.as_ref().map(|x| Reach::of_closed(x, edge)),
            needs,
            likes,
            clear,
            sizes,
            flat: layer.number("flat"),
            sides: layer.number("sides") as u32,
            segments: layer.number("segments") as u32,
            taper: layer.number("taper"),
            models: picked,
            colour_by,
            pairs: pairs(layer),
            lit_as_ground: layer.number("lit_as_ground"),
            stain: layer.number("stain"),
            blends: layer.number("ground_blend") > 0.0,
            stiffness: layer.number("stiffness"),
            reads,
            way,
        })
    }
}

fn pairs(layer: &PartFile) -> usize {
    match layer.get("colours") {
        Setting::Pairs(x) => x.len().max(1),
        _ => 1,
    }
}
