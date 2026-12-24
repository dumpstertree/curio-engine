//! Reading a `.plant` file. Anything that cannot be read or is out of range falls back and is reported as a `Fix`.
use crate::{Colour, Curve, Field, FieldKind, Fix, LayerFile, LayerType, Level, PlantFile, PlantState, Setting, Value, field};
use serde_yaml::Value as Yaml;

const GROUPS: [&str; 3] = ["crown", "bark", "leaf"];
const MAX_LAYERS: usize = 64;

pub fn read(text: &str) -> (PlantFile, Vec<Fix>) {
    let mut fixes = vec![];
    let mut plant = PlantFile::default();
    if text.trim().is_empty() {
        return (plant, fixes);
    }
    let root = match serde_yaml::from_str::<Yaml>(text) {
        Ok(Yaml::Mapping(map)) => map,
        Ok(Yaml::Null) => return (plant, fixes),
        Ok(_) => {
            fixes.push(Fix::new("", "the file is not a list of fields; started from an empty plant"));
            return (plant, fixes);
        }
        Err(e) => {
            fixes.push(Fix::new("", format!("the file is not YAML ({e}); started from an empty plant")));
            return (plant, fixes);
        }
    };
    for (key, value) in root {
        let Some(key) = key.as_str().map(str::to_string) else {
            fixes.push(Fix::new("", "a field without a name was left out"));
            continue;
        };
        match key.as_str() {
            "layers" => plant.layers = read_layers(&value, "layers", 0, &mut fixes),
            "levels" => plant.levels = read_levels(&value, &mut fixes),
            // always written as 1: the only format there is yet
            "format" => {
                if number(&value) != Some(1.0) {
                    fixes.push(Fix::new("format", "this editor knows format 1 only; read it as that"));
                }
            }
            "states" => plant.states = read_states(&value, &mut fixes),
            group if GROUPS.contains(&group) => {
                let Yaml::Mapping(map) = value else {
                    fixes.push(Fix::new(group, "is not a list of fields; left out"));
                    continue;
                };
                for (inner, value) in map {
                    let name = format!("{group}.{}", inner.as_str().unwrap_or("?"));
                    put(&mut plant.settings, &name, None, &value, &name, &mut fixes);
                }
            }
            name => put(&mut plant.settings, name, None, &value, name, &mut fixes),
        }
    }
    unique_ids(&mut plant, &mut fixes);
    let count = plant.all_layers().len();
    if count > MAX_LAYERS {
        fixes.push(Fix::new("layers", format!("{count} layers is more than {MAX_LAYERS}; the plant may be slow to grow")));
    }
    (plant, fixes)
}

fn put(settings: &mut std::collections::BTreeMap<String, Setting>, name: &str, layer: Option<LayerType>, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) {
    let Some(field) = field(name, layer) else {
        let whose = layer.map_or("a plant".to_string(), |x| format!("a {} layer", x.name()));
        fixes.push(Fix::new(at, format!("{whose} has no such field; left out")));
        return;
    };
    if let Some(setting) = setting(field, value, at, fixes) {
        settings.insert(name.to_string(), setting);
    }
}

/// The setting `value` gives `field`, put right where it can be. None leaves the default.
pub fn setting(field: &Field, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) -> Option<Setting> {
    let mut wrong = |what: &str| {
        fixes.push(Fix::new(at, format!("should be {what}; took the default")));
        None
    };
    let setting = match field.kind {
        FieldKind::Number | FieldKind::Whole => match number(value) {
            Some(x) => Setting::Number(x),
            None => return wrong("a number"),
        },
        FieldKind::OptionalNumber => match value {
            Yaml::Null => Setting::Maybe(None),
            Yaml::String(x) if x == "none" => Setting::Maybe(None),
            other => match number(other) {
                Some(x) => Setting::Maybe(Some(x)),
                None => return wrong("a number or none"),
            },
        },
        FieldKind::Toggle => match value.as_bool() {
            Some(x) => Setting::Toggle(x),
            None => return wrong("true or false"),
        },
        FieldKind::Choice(names) => match value.as_str() {
            Some(x) if names.contains(&x) => Setting::Text(x.to_string()),
            _ => return wrong(&format!("one of {}", names.join(", "))),
        },
        FieldKind::ChoiceOrPicture(_) | FieldKind::Text | FieldKind::Model => match value {
            Yaml::String(x) => Setting::Text(x.clone()),
            Yaml::Null => Setting::Text(String::new()),
            Yaml::Number(x) => Setting::Text(x.to_string()),
            _ => return wrong("text"),
        },
        FieldKind::Ranged | FieldKind::Placed | FieldKind::Along => match read_value(value) {
            Some(x) => Setting::Value(x),
            None => return wrong("a number or { value, vary, along }"),
        },
        FieldKind::Colour | FieldKind::OptionalColour => match value {
            Yaml::Null if field.kind == FieldKind::OptionalColour => Setting::Colour(None),
            Yaml::String(x) if x == "none" && field.kind == FieldKind::OptionalColour => Setting::Colour(None),
            other => match colour(other) {
                Some(x) => Setting::Colour(Some(x)),
                None => return wrong("a colour such as \"6e5444\""),
            },
        },
        FieldKind::Pair => match pair(value) {
            Some(x) => Setting::Pair(x),
            None => return wrong("two colours"),
        },
        FieldKind::Pairs => {
            let list: Option<Vec<[Colour; 2]>> = match value {
                Yaml::Sequence(items) if items.iter().all(|x| x.is_sequence()) => items.iter().map(pair).collect(),
                // one pair alone
                other => pair(other).map(|x| vec![x]),
            };
            match list.filter(|x| !x.is_empty()) {
                Some(x) => Setting::Pairs(x),
                None => return wrong("a list of colour pairs"),
            }
        }
        FieldKind::Vector(n) => match numbers(value).filter(|x| x.len() == n) {
            Some(x) => Setting::Numbers(x),
            None => return wrong(&format!("{n} numbers")),
        },
        FieldKind::Seeds => match numbers(value) {
            Some(x) => Setting::Numbers(x.into_iter().map(|x| x.max(0.0).round()).collect()),
            None => return wrong("a list of whole numbers"),
        },
        FieldKind::Curve => match curve(value) {
            Some(x) => Setting::Curve(x),
            None => return wrong("a list of [where, how much] points"),
        },
    };
    Some(clamped(field, setting, at, fixes))
}

/// `setting` within the field's range; a fix says so when it was not.
pub fn clamped(field: &Field, setting: Setting, at: &str, fixes: &mut Vec<Fix>) -> Setting {
    let whole = field.kind == FieldKind::Whole;
    let mut fit = |x: f32| -> f32 {
        let mut y = if x.is_finite() { x.clamp(field.min, field.max) } else { field.default.setting().number() };
        if whole {
            y = y.round();
        }
        if y != x {
            fixes.push(Fix::new(at, format!("{x} is outside {} to {}; made {y}", field.min, field.max)));
        }
        y
    };
    match setting {
        Setting::Number(x) if field.min < field.max || whole => Setting::Number(fit(x)),
        Setting::Maybe(Some(x)) => Setting::Maybe(Some(fit(x))),
        Setting::Value(mut v) => {
            v.value = fit(v.value);
            let vary = if v.vary.is_finite() { v.vary.max(0.0) } else { 0.0 };
            v.vary = if field.is_angle() { vary.min(180.0) } else { vary.min(1.0) };
            v.along.tidy();
            for p in &mut v.along.points {
                p[1] = p[1].clamp(-4.0, 4.0);
            }
            Setting::Value(v)
        }
        Setting::Numbers(list) if matches!(field.kind, FieldKind::Vector(_)) => Setting::Numbers(list.into_iter().map(&mut fit).collect()),
        Setting::Curve(mut c) => {
            c.tidy();
            Setting::Curve(c)
        }
        other => other,
    }
}

fn number(value: &Yaml) -> Option<f32> {
    match value {
        Yaml::Number(x) => x.as_f64().map(|x| x as f32),
        Yaml::String(x) => x.trim().parse().ok(),
        _ => None,
    }
}

fn numbers(value: &Yaml) -> Option<Vec<f32>> {
    value.as_sequence()?.iter().map(number).collect()
}

fn read_value(value: &Yaml) -> Option<Value> {
    if let Some(x) = number(value) {
        return Some(Value::plain(x));
    }
    let map = value.as_mapping()?;
    let get = |key: &str| map.get(Yaml::String(key.to_string()));
    let along = match get("along") {
        Some(x) => curve(x)?,
        None => Curve::flat(),
    };
    Some(Value::new(get("value").and_then(number)?, get("vary").map_or(Some(0.0), number)?, along))
}

fn curve(value: &Yaml) -> Option<Curve> {
    let points: Option<Vec<[f32; 2]>> = value
        .as_sequence()?
        .iter()
        .map(|p| match numbers(p)?.as_slice() {
            [a, b] => Some([*a, *b]),
            _ => None,
        })
        .collect();
    Some(Curve::new(&points?))
}

fn colour(value: &Yaml) -> Option<Colour> {
    match value {
        Yaml::String(x) => Colour::parse(x),
        // six digits that are all numbers are read as a number
        Yaml::Number(x) => Colour::parse(&format!("{:06}", x.as_u64()?)),
        _ => None,
    }
}

fn pair(value: &Yaml) -> Option<[Colour; 2]> {
    match value.as_sequence()?.as_slice() {
        [a, b] => Some([colour(a)?, colour(b)?]),
        [a] => colour(a).map(|x| [x, x]),
        _ => None,
    }
}

fn read_layers(value: &Yaml, at: &str, depth: usize, fixes: &mut Vec<Fix>) -> Vec<LayerFile> {
    let Some(list) = value.as_sequence() else {
        fixes.push(Fix::new(at, "should be a list of layers; left out"));
        return vec![];
    };
    if depth > 8 {
        fixes.push(Fix::new(at, "layers more than 8 deep were left out"));
        return vec![];
    }
    let mut out = vec![];
    for (i, item) in list.iter().enumerate() {
        let Some(map) = item.as_mapping() else {
            fixes.push(Fix::new(&format!("{at}/{i}"), "is not a layer; left out"));
            continue;
        };
        let get = |key: &str| map.get(Yaml::String(key.to_string()));
        let id = get("id").and_then(Yaml::as_str).map(str::to_string);
        let name = get("name").and_then(Yaml::as_str).unwrap_or("").to_string();
        let here = format!("{at}/{}", id.clone().unwrap_or_else(|| i.to_string()));
        let kind = match get("type").and_then(Yaml::as_str) {
            Some(x) => match LayerType::parse(x) {
                Some(kind) => kind,
                None => {
                    fixes.push(Fix::new(&here, format!("there is no layer type `{x}`; left out")));
                    continue;
                }
            },
            None => {
                fixes.push(Fix::new(&here, "has no type; left out"));
                continue;
            }
        };
        let kind = match (kind.is_ground(), depth) {
            (true, d) if d > 0 => {
                fixes.push(Fix::new(&here, format!("a {} grows from the ground, so it was made a branch", kind.name())));
                LayerType::Branch
            }
            (false, 0) if kind != LayerType::Root => {
                fixes.push(Fix::new(&here, format!("a {} needs a parent; left out", kind.name())));
                continue;
            }
            _ => kind,
        };
        let id = id.unwrap_or_else(|| if name.is_empty() { format!("{}_{i}", kind.name()) } else { name.to_lowercase().replace(' ', "_") });
        let mut layer = LayerFile::new(&id, kind);
        layer.name = name;
        for (key, value) in map {
            let key = key.as_str().unwrap_or("?");
            let at = format!("{here}/{key}");
            match key {
                "id" | "type" | "name" => {}
                "on" => match value.as_bool() {
                    Some(x) => layer.on = x,
                    None => fixes.push(Fix::new(&at, "should be true or false; left on")),
                },
                "layers" => {
                    let children = read_layers(value, &here, depth + 1, fixes);
                    if !kind.is_stem() && !children.is_empty() {
                        fixes.push(Fix::new(&at, format!("nothing grows from a {}; its layers were left out", kind.name())));
                    } else {
                        layer.layers = children;
                    }
                }
                other => put(&mut layer.settings, other, Some(kind), value, &at, fixes),
            }
        }
        out.push(layer);
    }
    out
}

fn read_levels(value: &Yaml, fixes: &mut Vec<Fix>) -> Vec<Level> {
    // a count alone keeps that many of the usual levels
    if let Some(n) = number(value) {
        let n = (n.round() as usize).clamp(1, 3);
        return Level::defaults().into_iter().take(n).collect();
    }
    let Some(list) = value.as_sequence() else {
        fixes.push(Fix::new("levels", "should be a list; took the usual three"));
        return Level::defaults();
    };
    let mut out = vec![];
    for (i, item) in list.iter().enumerate().take(6) {
        let usual = Level::defaults()
            .get(i)
            .cloned()
            .unwrap_or(Level::defaults()[2].clone());
        let get = |key: &str| item.get(key).and_then(number);
        let share = |x: Option<f32>, usual: f32| x.unwrap_or(usual).clamp(0.01, 1.0);
        out.push(Level {
            from: get("from").unwrap_or(usual.from).max(0.0),
            leaves: share(get("leaves"), usual.leaves),
            skip_under: get("skip_under").unwrap_or(usual.skip_under).max(0.0),
            sides: share(get("sides"), usual.sides),
            casts_shadows: item
                .get("casts_shadows")
                .and_then(Yaml::as_bool)
                .unwrap_or(true),
        });
    }
    if out.is_empty() {
        fixes.push(Fix::new("levels", "is empty; took the usual three"));
        return Level::defaults();
    }
    out[0].from = 0.0;
    for i in 1..out.len() {
        if out[i].from < out[i - 1].from {
            fixes.push(Fix::new(&format!("levels/{i}/from"), "is nearer than the level before; moved out to it"));
            out[i].from = out[i - 1].from;
        }
    }
    out
}

fn read_states(value: &Yaml, fixes: &mut Vec<Fix>) -> Vec<PlantState> {
    let Some(map) = value.as_mapping() else {
        fixes.push(Fix::new("states", "should be named sets of fields; left out"));
        return vec![];
    };
    let mut out = vec![];
    for (name, fields) in map {
        let mut state = PlantState {
            name: name.as_str().unwrap_or("?").to_string(),
            ..Default::default()
        };
        for field in PlantState::FIELDS {
            state.set(field, fields.get(field).and_then(number));
        }
        out.push(state);
    }
    out
}

fn unique_ids(plant: &mut PlantFile, fixes: &mut Vec<Fix>) {
    let mut seen: Vec<String> = vec![];
    fn walk(layers: &mut [LayerFile], seen: &mut Vec<String>, fixes: &mut Vec<Fix>) {
        for layer in layers {
            if seen.contains(&layer.id) {
                let id = (2..)
                    .map(|n| format!("{}_{n}", layer.id))
                    .find(|x| !seen.contains(x))
                    .unwrap();
                fixes.push(Fix::new(&format!("layers/{}", layer.id), format!("another layer has this id; renamed {id}")));
                layer.id = id;
            }
            seen.push(layer.id.clone());
            walk(&mut layer.layers, seen, fixes);
        }
    }
    walk(&mut plant.layers, &mut seen, fixes);
}
