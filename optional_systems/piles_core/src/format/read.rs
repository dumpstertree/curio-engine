//! Reading a `.pile` file. Anything that cannot be read or is out of range falls back and is reported as a `Fix`.
use crate::{Field, FieldKind, Fix, Level, Owner, PieceFile, PileFile, Setting, ShapeType, field};
use design_core::reading::{colour, curve, number, numbers, pair, varying};
use serde_yaml::Value as Yaml;
use std::collections::BTreeMap;

const MAX_PIECES: usize = 64;
const MAX_PARTS: usize = 64;

pub fn read(text: &str) -> (PileFile, Vec<Fix>) {
    let mut fixes = vec![];
    let mut pile = PileFile::default();
    if text.trim().is_empty() {
        return (pile, fixes);
    }
    let root = match serde_yaml::from_str::<Yaml>(text) {
        Ok(Yaml::Mapping(map)) => map,
        Ok(Yaml::Null) => return (pile, fixes),
        Ok(_) => {
            fixes.push(Fix::new("", "the file is not a list of fields; started from an empty pile"));
            return (pile, fixes);
        }
        Err(e) => {
            fixes.push(Fix::new("", format!("the file is not YAML ({e}); started from an empty pile")));
            return (pile, fixes);
        }
    };
    for (key, value) in root {
        let Some(key) = key.as_str().map(str::to_string) else {
            fixes.push(Fix::new("", "a field without a name was left out"));
            continue;
        };
        match key.as_str() {
            "pieces" => pile.pieces = read_pieces(&value, "pieces", false, &mut fixes),
            "levels" => pile.levels = read_levels(&value, &mut fixes),
            // always written as 1: the only format there is yet
            "format" => {
                if number(&value) != Some(1.0) {
                    fixes.push(Fix::new("format", "this editor knows format 1 only; read it as that"));
                }
            }
            "heap" => {
                let Yaml::Mapping(map) = value else {
                    fixes.push(Fix::new("heap", "is not a list of fields; left out"));
                    continue;
                };
                for (inner, value) in map {
                    let name = format!("heap.{}", inner.as_str().unwrap_or("?"));
                    put(&mut pile.settings, &name, Owner::Pile, &value, &name, &mut fixes);
                }
            }
            name => put(&mut pile.settings, name, Owner::Pile, &value, name, &mut fixes),
        }
    }
    (pile, fixes)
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
        FieldKind::Number | FieldKind::Whole => (number(value).map(Setting::Number), "a number".to_string()),
        FieldKind::Toggle => (value.as_bool().map(Setting::Toggle), "true or false".to_string()),
        FieldKind::Choice(names) => (choice(names, value), format!("one of {}", names.join(", "))),
        FieldKind::ChoiceOrCurve(names) => (choice(names, value).or(curve(value).map(Setting::Curve)), format!("one of {}, or a list of [where, how much] points", names.join(", "))),
        FieldKind::Text => (
            match value {
                Yaml::String(x) => Some(Setting::Text(x.clone())),
                Yaml::Null => Some(Setting::Text(String::new())),
                Yaml::Number(x) => Some(Setting::Text(x.to_string())),
                _ => None,
            },
            "text".to_string(),
        ),
        FieldKind::Models => (models(value).map(Setting::Weights), "paths, each with a weight".to_string()),
        FieldKind::Ranged | FieldKind::Out => (varying(value, "out").map(Setting::Value), "a number or { value, vary, out }".to_string()),
        FieldKind::OptionalColour => (
            match value {
                Yaml::Null => Some(Setting::Colour(None)),
                Yaml::String(x) if x == "none" => Some(Setting::Colour(None)),
                other => colour(other).map(|x| Setting::Colour(Some(x))),
            },
            "a colour such as \"6e5444\", or none".to_string(),
        ),
        FieldKind::Pair => (pair(value).map(Setting::Pair), "two colours".to_string()),
        FieldKind::Pairs => {
            let list = match value {
                Yaml::Sequence(items) if items.iter().all(|x| x.is_sequence()) => items.iter().map(pair).collect(),
                // one pair alone
                other => pair(other).map(|x| vec![x]),
            };
            (list.filter(|x: &Vec<_>| !x.is_empty()).map(Setting::Pairs), "a list of colour pairs".to_string())
        }
        FieldKind::Vector(n) => (
            numbers(value)
                .filter(|x| x.len() == n)
                .map(Setting::Numbers),
            format!("{n} numbers"),
        ),
        FieldKind::Seeds => (numbers(value).map(|x| Setting::Numbers(x.into_iter().map(|x| x.max(0.0).round()).collect())), "a list of whole numbers".to_string()),
        FieldKind::Curve => (curve(value).map(Setting::Curve), "a list of [where, how much] points".to_string()),
    };
    match setting {
        Some(x) => Some(clamped(field, x, at, fixes)),
        None => {
            fixes.push(Fix::new(at, format!("should be {wanted}; took the default")));
            None
        }
    }
}

fn choice(names: &[&str], value: &Yaml) -> Option<Setting> {
    value
        .as_str()
        .filter(|x| names.contains(x))
        .map(|x| Setting::Text(x.to_string()))
}

// a map of weights, a list of names, or one name
fn models(value: &Yaml) -> Option<Vec<(String, f32)>> {
    match value {
        Yaml::Null => Some(vec![]),
        Yaml::String(x) => Some(vec![(x.clone(), 1.0)]),
        Yaml::Sequence(list) => list
            .iter()
            .map(|x| x.as_str().map(|x| (x.to_string(), 1.0)))
            .collect(),
        Yaml::Mapping(map) => map
            .iter()
            .map(|(name, weight)| Some((name.as_str()?.to_string(), number(weight)?)))
            .collect(),
        _ => None,
    }
}

/// `setting` within the field's range; a fix says so when it was not.
pub fn clamped(field: &Field, setting: Setting, at: &str, fixes: &mut Vec<Fix>) -> Setting {
    let mut fit = |x: f32| -> f32 {
        let mut y = if x.is_finite() { x.clamp(field.min, field.max) } else { field.default.setting().number() };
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
            v.along.tidy();
            for p in &mut v.along.points {
                p[1] = p[1].clamp(0.0, 4.0);
            }
            Setting::Value(v)
        }
        Setting::Numbers(list) if matches!(field.kind, FieldKind::Vector(_)) => Setting::Numbers(list.into_iter().map(&mut fit).collect()),
        Setting::Numbers(mut list) => {
            list.retain(|x| x.is_finite());
            Setting::Numbers(list)
        }
        Setting::Weights(list) => Setting::Weights(list.into_iter().map(|(name, x)| (name, fit(x))).collect()),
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

fn read_pieces(value: &Yaml, at: &str, parts: bool, fixes: &mut Vec<Fix>) -> Vec<PieceFile> {
    let what = if parts { "part" } else { "piece" };
    let Some(list) = value.as_sequence() else {
        fixes.push(Fix::new(at, format!("should be a list of {what}s; left out")));
        return vec![];
    };
    let most = if parts { MAX_PARTS } else { MAX_PIECES };
    if list.len() > most {
        fixes.push(Fix::new(at, format!("{} {what}s is more than {most}; the last were left out", list.len())));
    }
    let mut out: Vec<PieceFile> = vec![];
    for (i, item) in list.iter().take(most).enumerate() {
        let Some(map) = item.as_mapping() else {
            fixes.push(Fix::new(&format!("{at}/{i}"), format!("is not a {what}; left out")));
            continue;
        };
        let get = |key: &str| map.get(Yaml::String(key.to_string()));
        let name = get("name").and_then(Yaml::as_str).unwrap_or("").to_string();
        let given = match get("id") {
            Some(Yaml::String(x)) => Some(x.clone()),
            Some(Yaml::Number(x)) => Some(x.to_string()),
            _ => None,
        };
        let here = format!("{at}/{}", given.clone().unwrap_or_else(|| i.to_string()));
        let shape = match get("shape").and_then(Yaml::as_str) {
            None => {
                fixes.push(Fix::new(&here, "has no shape; made a stone"));
                ShapeType::Stone
            }
            Some(x) => match ShapeType::parse(x) {
                Some(shape) if parts && !shape.is_simple() => {
                    fixes.push(Fix::new(&here, format!("a part cannot be `{x}`; left out")));
                    continue;
                }
                Some(shape) => shape,
                None => {
                    fixes.push(Fix::new(&here, format!("there is no shape `{x}`; made a stone")));
                    ShapeType::Stone
                }
            },
        };
        let wanted = given.unwrap_or_else(|| if name.is_empty() { shape.name().to_string() } else { name.clone() });
        let id = if out.iter().any(|x| x.id == wanted) || wanted.is_empty() {
            let id = PileFile::new_id(&out, &wanted);
            if get("id").is_some() {
                fixes.push(Fix::new(&here, format!("another {what} has this id; renamed {id}")));
            }
            id
        } else {
            wanted
        };
        let mut piece = if parts { PieceFile::new_part(&id, shape) } else { PieceFile::new(&id, shape) };
        piece.name = name;
        for (key, value) in map {
            let key = key.as_str().unwrap_or("?");
            let at = format!("{here}/{key}");
            match key {
                "id" | "shape" | "name" => {}
                "on" => match value.as_bool() {
                    Some(x) => piece.on = x,
                    None => fixes.push(Fix::new(&at, "should be true or false; left on")),
                },
                "parts" if shape == ShapeType::Parts => piece.parts = read_pieces(value, &at, true, fixes),
                other => {
                    let owner = piece.owner();
                    put(&mut piece.settings, other, owner, value, &at, fixes);
                }
            }
        }
        out.push(piece);
    }
    out
}

fn read_levels(value: &Yaml, fixes: &mut Vec<Fix>) -> Vec<Level> {
    let usual = Level::defaults();
    // a count alone keeps that many of the usual levels
    if let Some(n) = number(value) {
        return usual
            .into_iter()
            .take((n.round() as usize).clamp(1, 3))
            .collect();
    }
    let Some(list) = value.as_sequence() else {
        fixes.push(Fix::new("levels", "should be a list; took the usual three"));
        return usual;
    };
    let mut out: Vec<Level> = vec![];
    for (i, item) in list.iter().enumerate().take(6) {
        let usual = &usual[i.min(2)];
        let mut get = |key: &str, usual: f32, lo: f32, hi: f32| {
            let Some(value) = item.get(key) else { return usual };
            let given = number(value).filter(|x| x.is_finite());
            let x = given.unwrap_or(usual).clamp(lo, hi);
            if given != Some(x) {
                fixes.push(Fix::new(&format!("levels/{i}/{key}"), format!("should be a number from {lo} to {hi}; made {x}")));
            }
            x
        };
        out.push(Level {
            from: get("from", usual.from, 0.0, 10_000.0),
            keep: get("keep", usual.keep, 0.0, 1.0),
            detail: get("detail", usual.detail, 0.0, 1.0),
            casts_shadows: item
                .get("casts_shadows")
                .and_then(Yaml::as_bool)
                .unwrap_or(true),
        });
    }
    if out.is_empty() {
        fixes.push(Fix::new("levels", "is empty; took the usual three"));
        return usual;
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
