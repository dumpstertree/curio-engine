//! Reading a `.cover` file. Anything that cannot be read or is out of range falls back and is reported as a `Fix`.
use crate::{CoverFile, ElementType, Field, FieldKind, Fix, Owner, PartFile, Setting, field};
use design_core::reading::{colour, curve, number, numbers, pair, varying};
use placement_core::PlacementFile;
use serde_yaml::{Mapping, Value as Yaml};
use std::collections::BTreeMap;

const MAX_LAYERS: usize = 32;
/// The most patterns a cover can have.
pub const MAX_PATTERNS: usize = 16;

pub fn read(text: &str) -> (CoverFile, Vec<Fix>) {
    let mut fixes = vec![];
    let mut cover = CoverFile::default();
    if text.trim().is_empty() {
        return (cover, fixes);
    }
    let root = match serde_yaml::from_str::<Yaml>(text) {
        Ok(Yaml::Mapping(map)) => map,
        Ok(Yaml::Null) => return (cover, fixes),
        Ok(_) => {
            fixes.push(Fix::new("", "the file is not a list of fields; started from an empty cover"));
            return (cover, fixes);
        }
        Err(e) => {
            fixes.push(Fix::new("", format!("the file is not YAML ({e}); started from an empty cover")));
            return (cover, fixes);
        }
    };
    for (key, value) in root {
        let Some(key) = key.as_str().map(str::to_string) else {
            fixes.push(Fix::new("", "a field without a name was left out"));
            continue;
        };
        match key.as_str() {
            "layers" => cover.layers = read_layers(&value, &mut fixes),
            "fields" => cover.patterns = read_patterns(&value, &mut fixes),
            "maps" => cover.ground = read_maps(value, &mut fixes),
            // always written as 1: the only format there is yet
            "format" => {
                if number(&value) != Some(1.0) {
                    fixes.push(Fix::new("format", "this editor knows format 1 only; read it as that"));
                }
            }
            name => put(&mut cover.settings, name, Owner::Cover, &value, name, &mut fixes),
        }
    }
    if cover.number("far") <= cover.number("near") {
        let far = cover.number("near") + 1.0;
        fixes.push(Fix::new("far", format!("is not further than `near`; made {far}")));
        cover
            .settings
            .insert("far".to_string(), Setting::Number(far));
    }
    names_in_use(&mut cover, &mut fixes);
    (cover, fixes)
}

// placement reads its own maps, so a map is the same thing in both files
fn read_maps(value: Yaml, fixes: &mut Vec<Fix>) -> PlacementFile {
    let mut map = Mapping::new();
    map.insert(Yaml::String("maps".to_string()), value);
    let (file, wrong) = PlacementFile::read(&serde_yaml::to_string(&map).unwrap_or_default());
    fixes.extend(wrong.iter().map(|x| Fix::new(&x.at, x.what.clone())));
    PlacementFile { maps: file.maps, ..Default::default() }
}

// a field that follows a pattern the file does not have follows none
fn names_in_use(cover: &mut CoverFile, fixes: &mut Vec<Fix>) {
    let known: Vec<String> = cover.patterns.iter().map(|x| x.id.clone()).collect();
    for layer in &mut cover.layers {
        for (name, setting) in &mut layer.settings {
            let by = match setting {
                Setting::Value(v) => &mut v.by,
                Setting::Text(x) if name == "colour_by" => x,
                _ => continue,
            };
            if !by.is_empty() && !known.contains(by) {
                fixes.push(Fix::new(&format!("layers/{}/{name}", layer.id), format!("there is no field `{by}`; follows none")));
                by.clear();
            }
        }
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
        FieldKind::Text | FieldKind::Pattern | FieldKind::ChoiceOrPath(_) => (text(value).map(Setting::Text), "text"),
        FieldKind::Models => (weights(value).map(Setting::Weights), "paths, each with a weight"),
        FieldKind::Clear => (weights(value).map(Setting::Weights), "names of shapes, each with a distance"),
        FieldKind::Varying | FieldKind::Following => (following(field, value, at, fixes).map(Setting::Value), "a number or { value, vary, by }"),
        FieldKind::Needs => (needs(value).map(Setting::Spans), "names, each with [lowest, highest]"),
        FieldKind::Likes => (likes(value).map(Setting::Spans), "names, each with { at, weight }"),
        FieldKind::OptionalColour => (
            match value {
                Yaml::Null => Some(Setting::Colour(None)),
                Yaml::String(x) if x == "none" => Some(Setting::Colour(None)),
                other => colour(other).map(|x| Setting::Colour(Some(x))),
            },
            "a colour such as \"6e5444\", or none",
        ),
        FieldKind::Pair => (pair(value).map(Setting::Pair), "two colours"),
        FieldKind::Pairs => {
            let list = match value {
                Yaml::Sequence(items) if items.iter().all(|x| x.is_sequence()) => items.iter().map(pair).collect(),
                // one pair alone
                other => pair(other).map(|x| vec![x]),
            };
            (list.filter(|x: &Vec<_>| !x.is_empty()).map(Setting::Pairs), "a list of colour pairs")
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

fn following(field: &Field, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) -> Option<design_core::Value> {
    let mut out = varying(value, "along")?;
    for (key, value) in value.as_mapping().into_iter().flatten() {
        match key.as_str().unwrap_or("?") {
            "value" => {}
            "vary" if field.kind == FieldKind::Varying => {}
            "by" => match text(value) {
                Some(x) => out.by = x,
                None => fixes.push(Fix::new(at, "`by` should be a field's name; follows none")),
            },
            other => fixes.push(Fix::new(at, format!("takes no `{other}`; left out"))),
        }
    }
    if field.kind == FieldKind::Following {
        out.vary = 0.0;
    }
    out.along = Default::default();
    Some(out)
}

// a map of weights, a list of names, or one name
fn weights(value: &Yaml) -> Option<Vec<(String, f32)>> {
    match value {
        Yaml::Null => Some(vec![]),
        Yaml::String(x) => Some(vec![(x.clone(), 1.0)]),
        Yaml::Sequence(list) => list
            .iter()
            .map(|x| x.as_str().map(|x| (x.to_string(), 1.0)))
            .collect(),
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
        Setting::Value(mut v) => {
            v.value = fit(v.value);
            v.vary = if v.vary.is_finite() { v.vary.clamp(0.0, 1.0) } else { 0.0 };
            Setting::Value(v)
        }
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

fn read_patterns(value: &Yaml, fixes: &mut Vec<Fix>) -> Vec<PartFile> {
    let mut out: Vec<PartFile> = vec![];
    let Some(map) = value.as_mapping() else {
        if !value.is_null() {
            fixes.push(Fix::new("fields", "should be names, each with its settings; left out"));
        }
        return out;
    };
    if map.len() > MAX_PATTERNS {
        fixes.push(Fix::new("fields", format!("{} fields is more than {MAX_PATTERNS}; the last were left out", map.len())));
    }
    for (name, value) in map.iter().take(MAX_PATTERNS) {
        let Some(id) = text(name).filter(|x| !x.trim().is_empty()) else {
            fixes.push(Fix::new("fields", "a field without a name was left out"));
            continue;
        };
        let at = format!("fields/{id}");
        let mut pattern = PartFile::pattern(&id);
        match value {
            Yaml::Null => {}
            Yaml::Mapping(map) => {
                for (key, value) in map {
                    let key = key.as_str().unwrap_or("?");
                    put(&mut pattern.settings, key, Owner::Pattern, value, &format!("{at}/{key}"), fixes);
                }
            }
            _ => fixes.push(Fix::new(&at, "should be a list of settings; took the defaults")),
        }
        out.push(pattern);
    }
    out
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
        let element = match get("element").and_then(Yaml::as_str) {
            None => {
                fixes.push(Fix::new(&here, "has no element; made of strands"));
                ElementType::Strand
            }
            Some(x) => ElementType::parse(x).unwrap_or_else(|| {
                fixes.push(Fix::new(&here, format!("there is no element `{x}`; made of strands")));
                ElementType::Strand
            }),
        };
        let wanted = given
            .clone()
            .unwrap_or_else(|| if name.is_empty() { element.name().to_string() } else { name.clone() });
        let id = if out.iter().any(|x| x.id == wanted) {
            let id = CoverFile::new_id(&out, &wanted);
            if given.is_some() {
                fixes.push(Fix::new(&here, format!("another layer has this id; renamed {id}")));
            }
            id
        } else {
            wanted
        };
        let mut layer = PartFile::layer(&id, element);
        layer.name = name;
        for (key, value) in map {
            let key = key.as_str().unwrap_or("?");
            let at = format!("{here}/{key}");
            match key {
                "id" | "element" | "name" => {}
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
