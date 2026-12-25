//! Reading a `.surface` file. Anything that cannot be read or is out of range falls back and is reported as a `Fix`.
use crate::{Field, FieldKind, Fix, LayerType, Owner, PartFile, Setting, SurfaceFile, field};
use design_core::reading::{colour, curve, number, numbers};
use placement_core::PlacementFile;
use serde_yaml::{Mapping, Value as Yaml};
use std::collections::BTreeMap;

/// The most layers a surface can have.
pub const MAX_LAYERS: usize = 32;

pub fn read(text: &str) -> (SurfaceFile, Vec<Fix>) {
    let mut fixes = vec![];
    let mut surface = SurfaceFile::default();
    if text.trim().is_empty() {
        return (surface, fixes);
    }
    let root = match serde_yaml::from_str::<Yaml>(text) {
        Ok(Yaml::Mapping(map)) => map,
        Ok(Yaml::Null) => return (surface, fixes),
        Ok(_) => {
            fixes.push(Fix::new("", "the file is not a list of fields; started from an empty surface"));
            return (surface, fixes);
        }
        Err(e) => {
            fixes.push(Fix::new("", format!("the file is not YAML ({e}); started from an empty surface")));
            return (surface, fixes);
        }
    };
    for (key, value) in root {
        let Some(key) = key.as_str().map(str::to_string) else {
            fixes.push(Fix::new("", "a field without a name was left out"));
            continue;
        };
        match key.as_str() {
            "layers" => surface.layers = read_layers(&value, &mut fixes),
            "base" => read_part(&mut surface.base, &value, &mut fixes),
            "pattern" => read_part(&mut surface.pattern, &value, &mut fixes),
            "maps" => surface.ground = read_maps(value, &mut fixes),
            // always written as 1: the only format there is yet
            "format" => {
                if number(&value) != Some(1.0) {
                    fixes.push(Fix::new("format", "this editor knows format 1 only; read it as that"));
                }
            }
            name => put(&mut surface.settings, name, Owner::Surface, &value, name, &mut fixes),
        }
    }
    (surface, fixes)
}

// placement reads its own maps, so a map is the same thing in both files
fn read_maps(value: Yaml, fixes: &mut Vec<Fix>) -> PlacementFile {
    let mut map = Mapping::new();
    map.insert(Yaml::String("maps".to_string()), value);
    let (file, wrong) = PlacementFile::read(&serde_yaml::to_string(&map).unwrap_or_default());
    fixes.extend(wrong.iter().map(|x| Fix::new(&x.at, x.what.clone())));
    PlacementFile { maps: file.maps, ..Default::default() }
}

fn read_part(part: &mut PartFile, value: &Yaml, fixes: &mut Vec<Fix>) {
    match value {
        Yaml::Null => {}
        Yaml::Mapping(map) => {
            for (key, value) in map {
                let key = key.as_str().unwrap_or("?");
                put(&mut part.settings, key, part.owner, value, &format!("{}/{key}", part.id), fixes);
            }
        }
        _ => fixes.push(Fix::new(&part.id, "should be a list of settings; took the defaults")),
    }
}

fn put(settings: &mut BTreeMap<String, Setting>, name: &str, owner: Owner, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) {
    let Some(field) = field(name, owner) else {
        fixes.push(Fix::new(at, format!("{} has no such field; left out", owner.title())));
        return;
    };
    if let Some(setting) = setting(field, value, at, fixes) {
        settings.insert(name.to_string(), setting);
    }
}

/// The setting `value` gives `field`, put right where it can be. None leaves the default.
pub fn setting(field: &Field, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) -> Option<Setting> {
    let (setting, wanted) = match field.kind {
        FieldKind::Number | FieldKind::Whole => (number(value).map(Setting::Number), "a number"),
        FieldKind::Toggle => (value.as_bool().map(Setting::Toggle), "true or false"),
        FieldKind::Text | FieldKind::Picture | FieldKind::Map | FieldKind::Spot => (text(value).map(Setting::Text), "text"),
        FieldKind::Choice(names) => {
            let name = text(value);
            if let Some(name) = name.as_ref().filter(|x| !names.contains(&x.as_str())) {
                fixes.push(Fix::new(at, format!("there is no `{name}`; it can be {}. Took the default", names.join(", "))));
                return None;
            }
            (name.map(Setting::Text), "one of its names")
        }
        FieldKind::Two => (two(value).map(|x| Setting::Numbers(x.to_vec())), "two numbers"),
        FieldKind::Clear => (weights(value).map(Setting::Weights), "names of shapes, each with a distance"),
        FieldKind::Needs => (needs(value).map(Setting::Spans), "names, each with [lowest, highest]"),
        FieldKind::Likes => (likes(value).map(Setting::Spans), "names, each with { at, weight }"),
        FieldKind::Colour => (colour(value).map(|x| Setting::Colour(Some(x))), "a colour such as \"6e5444\""),
        FieldKind::Colours => {
            let list = match value {
                Yaml::Sequence(items) => items.iter().map(colour).collect(),
                // one alone
                other => colour(other).map(|x| vec![x]),
            };
            (
                list.filter(|x: &Vec<_>| !x.is_empty())
                    .map(Setting::Colours),
                "a list of colours",
            )
        }
        FieldKind::Seeds => (numbers(value).map(|x| Setting::Numbers(x.into_iter().map(|x| x.max(0.0).round()).collect())), "a list of whole numbers"),
        FieldKind::Curve => (curve(value).map(Setting::Curve), "a list of [where, how much] points"),
    };
    match setting {
        Some(x) => Some(clamped(field, x, at, fixes)),
        None => {
            fixes.push(Fix::new(at, format!("should be {wanted}; took the default")));
            None
        }
    }
}

fn text(value: &Yaml) -> Option<String> {
    match value {
        Yaml::String(x) => Some(x.clone()),
        Yaml::Null => Some(String::new()),
        Yaml::Number(x) => Some(x.to_string()),
        _ => None,
    }
}

// one number alone is both
fn two(value: &Yaml) -> Option<[f32; 2]> {
    if let Some(x) = number(value) {
        return Some([x, x]);
    }
    match numbers(value)?.as_slice() {
        [a, b] => Some([*a, *b]),
        _ => None,
    }
}

fn weights(value: &Yaml) -> Option<Vec<(String, f32)>> {
    match value {
        Yaml::Null => Some(vec![]),
        Yaml::Mapping(map) => map
            .iter()
            .map(|(name, weight)| Some((text(name)?, number(weight)?)))
            .collect(),
        _ => None,
    }
}

fn needs(value: &Yaml) -> Option<Vec<(String, [f32; 2])>> {
    value
        .as_mapping()?
        .iter()
        .map(|(name, range)| match numbers(range)?.as_slice() {
            [a, b] => Some((text(name)?, [a.min(*b), b.max(*a)])),
            _ => None,
        })
        .collect()
}

fn likes(value: &Yaml) -> Option<Vec<(String, [f32; 2])>> {
    value
        .as_mapping()?
        .iter()
        .map(|(name, like)| {
            let part = |key: &str| like.get(key).map_or(Some(1.0), number);
            // a number alone is the value liked best
            let like = match number(like) {
                Some(at) => [at, 1.0],
                None if like.is_mapping() => [part("at")?, part("weight")?],
                None => return None,
            };
            Some((text(name)?, like))
        })
        .collect()
}

/// `setting` within the field's range; a fix says so when it was not.
pub fn clamped(field: &Field, setting: Setting, at: &str, fixes: &mut Vec<Fix>) -> Setting {
    let mut fit = |x: f32| -> f32 {
        let mut y = if x.is_finite() { x.clamp(field.min, field.max) } else { field.default.setting().number().clamp(field.min, field.max) };
        if field.kind == FieldKind::Whole {
            y = y.round();
        }
        if y != x {
            fixes.push(Fix::new(at, format!("{x} is outside {} to {}; made {y}", field.min, field.max)));
        }
        y
    };
    match setting {
        Setting::Number(x) => Setting::Number(fit(x)),
        Setting::Numbers(list) if field.kind == FieldKind::Two => Setting::Numbers(list.into_iter().map(fit).collect()),
        Setting::Numbers(mut list) => {
            list.retain(|x| x.is_finite());
            Setting::Numbers(list)
        }
        Setting::Weights(list) => Setting::Weights(list.into_iter().map(|(name, x)| (name, fit(x))).collect()),
        Setting::Spans(list) => Setting::Spans(
            list.into_iter()
                .map(|(name, x)| (name, x.map(&mut fit)))
                .collect(),
        ),
        Setting::Curve(mut c) => {
            c.tidy();
            for p in &mut c.points {
                p[1] = fit(p[1]);
            }
            Setting::Curve(c)
        }
        other => other,
    }
}

fn read_layers(value: &Yaml, fixes: &mut Vec<Fix>) -> Vec<PartFile> {
    let Some(list) = value.as_sequence() else {
        if !value.is_null() {
            fixes.push(Fix::new("layers", "should be a list of layers; left out"));
        }
        return vec![];
    };
    if list.len() > MAX_LAYERS {
        fixes.push(Fix::new("layers", format!("{} layers is more than {MAX_LAYERS}; the last were left out", list.len())));
    }
    let mut out: Vec<PartFile> = vec![];
    for (i, item) in list.iter().take(MAX_LAYERS).enumerate() {
        let Some(map) = item.as_mapping() else {
            fixes.push(Fix::new(&format!("layers/{i}"), "is not a layer; left out"));
            continue;
        };
        let get = |key: &str| map.get(Yaml::String(key.to_string()));
        let name = get("name").and_then(Yaml::as_str).unwrap_or("").to_string();
        let given = get("id").and_then(text).filter(|x| !x.is_empty());
        let here = format!("layers/{}", given.clone().unwrap_or_else(|| i.to_string()));
        let kind = match get("type").and_then(Yaml::as_str) {
            None => {
                fixes.push(Fix::new(&here, "has no type; made a stain"));
                LayerType::Stain
            }
            Some(x) => LayerType::parse(x).unwrap_or_else(|| {
                fixes.push(Fix::new(&here, format!("there is no layer type `{x}`; made a stain")));
                LayerType::Stain
            }),
        };
        let wanted = given
            .clone()
            .unwrap_or_else(|| if name.is_empty() { kind.name().to_string() } else { name.clone() });
        let id = if out.iter().any(|x| x.id == wanted) {
            let id = SurfaceFile::new_id(&out, &wanted);
            if given.is_some() {
                fixes.push(Fix::new(&here, format!("another layer has this id; renamed {id}")));
            }
            id
        } else {
            wanted
        };
        let mut layer = PartFile::layer(&id, kind);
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
                other => put(&mut layer.settings, other, layer.owner, value, &at, fixes),
            }
        }
        out.push(layer);
    }
    out
}
