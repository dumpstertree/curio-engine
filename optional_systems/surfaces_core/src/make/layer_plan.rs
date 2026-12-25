use crate::make::follows::Follows;
use crate::make::mark_plan::MarkPlan;
use crate::make::own_map::OwnMap;
use crate::make::source::Source;
use crate::make::spot_plan::SpotPlan;
use crate::{Colour, Curve, Fix, LayerType, Picture, Setting, SurfaceFile};
use design_core::rng::{Rng, hash};
use placement_core::{Space, SpaceMaps};
use std::sync::Arc;

/// A layer, its names looked up and its fields read, so making it looks nothing up.
#[derive(Debug, Clone)]
pub struct LayerPlan {
    /// Its place in the file.
    pub index: usize,
    pub id: String,
    pub kind: LayerType,
    pub key: u64,
    pub amount: f32,
    pub with_age: Curve,
    pub size: f32,
    pub length: f32,
    pub single: f32,
    pub forks: f32,
    pub follows: Follows,
    pub spread: f32,
    pub needs: Vec<(Source, [f32; 2])>,
    pub likes: Vec<(Source, [f32; 2])>,
    /// Shapes of the space by their place in it, and the distance kept.
    pub clear: Vec<(usize, f32)>,
    pub rises: bool,
    /// Where a run starts; none starts from an edge.
    pub spots: Option<Vec<SpotPlan>>,
    pub marks: Vec<MarkPlan>,
    pub leaves: String,
    pub colours: Vec<Colour>,
    pub strength: f32,
    pub width: f32,
    pub spill: f32,
    pub soft: f32,
    pub ragged: f32,
}

impl LayerPlan {
    /// `spots` finds the places of a name, or those of no name.
    #[allow(clippy::too_many_arguments)]
    pub fn new(file: &SurfaceFile, index: usize, space: Option<&Space>, maps: &SpaceMaps, seed: u64, pictures: &[(String, Picture)], spots: impl Fn(&str) -> Vec<SpotPlan>, fixes: &mut Vec<Fix>) -> Option<LayerPlan> {
        let layer = &file.layers[index];
        let kind = layer.kind().filter(|_| layer.on)?;
        let at = |name: &str| format!("layers/{}/{name}", layer.id);
        let mut sources = |name: &str| -> Vec<(Source, [f32; 2])> {
            let Setting::Spans(list) = layer.get(name) else { return vec![] };
            list.into_iter()
                .filter_map(|(id, span)| {
                    let source = match OwnMap::parse(&id) {
                        Some(x) => Some(Source::Own(x)),
                        None => maps.get(&id).map(Source::Map),
                    };
                    if source.is_none() {
                        fixes.push(Fix::new(&at(name), format!("the ground has no map `{id}`; left out")));
                    }
                    Some((source?, span))
                })
                .collect()
        };
        let (needs, likes) = (sources("needs"), sources("likes"));
        let mut clear = vec![];
        if let Setting::Weights(list) = layer.get("clear") {
            for (name, distance) in list {
                match space.and_then(|x| x.shapes.iter().position(|x| x.name == name)) {
                    Some(i) => clear.push((i, distance)),
                    None => fixes.push(Fix::new(&at("clear"), format!("the space has no shape `{name}`; keeps clear of nothing"))),
                }
            }
        }
        let mut with_age = layer.curve("with_age");
        if kind != LayerType::Mark {
            let mut most = f32::MIN;
            let mut fell = false;
            for p in &mut with_age.points {
                fell |= p[1] < most;
                most = most.max(p[1]);
                p[1] = most;
            }
            if fell {
                fixes.push(Fix::new(&at("with_age"), "falls with age, and wear never heals; kept at its highest from there on"));
            }
        }
        let spot = layer.text("at");
        let mut found = vec![];
        if kind == LayerType::Mark || (kind == LayerType::Run && !spot.is_empty()) {
            found = spots(&spot);
            if found.is_empty() && !spot.is_empty() {
                fixes.push(Fix::new(&at("at"), format!("nothing here is called `{spot}`; it is nowhere")));
            }
        }
        let mut marks = vec![];
        if kind == LayerType::Mark {
            let name = layer.text("picture");
            match pictures
                .iter()
                .find(|x| x.0 == name && x.1.width > 0 && x.1.height > 0)
            {
                Some((_, picture)) => {
                    let picture = Arc::new(picture.clone());
                    marks = found
                        .iter()
                        .map(|x| MarkPlan::new(x, picture.clone(), layer.number("size"), layer.two("offset"), layer.number("turn")))
                        .collect();
                }
                None if name.is_empty() => fixes.push(Fix::new(&at("picture"), "names no picture; nothing is painted")),
                None => fixes.push(Fix::new(&at("picture"), format!("there is no picture `{name}`; nothing is painted"))),
            }
        }
        Some(LayerPlan {
            index,
            id: layer.id.clone(),
            kind,
            key: Rng::new(&[seed, hash(&layer.id), layer.number("reseed") as u64]).next(),
            amount: layer.number("amount"),
            with_age,
            size: layer.number("size").max(1e-3),
            length: layer.number("length").max(1e-3),
            single: layer.number("single"),
            forks: layer.number("forks"),
            follows: Follows::parse(&layer.text("follows")),
            spread: layer.number("spread").max(1e-3),
            needs,
            likes,
            clear,
            rises: layer.get("rises").toggle(),
            spots: (kind == LayerType::Run && !spot.is_empty()).then_some(found),
            marks,
            leaves: layer.text("leaves"),
            colours: layer.colours("colours"),
            strength: layer.number("strength"),
            width: layer.number("width"),
            spill: layer.number("spill"),
            soft: layer.number("soft"),
            ragged: layer.number("ragged"),
        })
    }

    /// How much of it there is where the surface is as old as `age`.
    pub fn amount(&self, age: f32) -> f32 {
        self.amount * self.with_age.at(age).clamp(0.0, 1.0)
    }

    /// Whether it asks for the map `x` of its own.
    pub fn reads(&self, x: OwnMap) -> bool {
        self.needs
            .iter()
            .chain(&self.likes)
            .any(|s| matches!(s.0, Source::Own(y) if y == x))
    }
}
