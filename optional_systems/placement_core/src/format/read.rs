//! Reading a `.placement` file. Anything that cannot be read or is out of range falls back and is reported as a `Fix`.
use crate::format::yaml::{number, numbers, root, text};
use crate::{Around, At, Colour, Curve, Data, Field, FieldKind, Fix, Like, ListKind, MapType, Owner, Piece, PlacementFile, Setting, StandIn, Turn, field};
use serde_yaml::Value as Yaml;

// a file with more was not made by hand, and would only be slow
const MAX_PIECES: usize = 1000;

pub fn read(source: &str) -> (PlacementFile, Vec<Fix>) {
    let mut fixes = vec![];
    let mut file = PlacementFile::default();
    let map = match root(source) {
        Ok(map) => map,
        Err(e) => {
            fixes.push(Fix::new("", format!("{e}; started from an empty one")));
            return (file, fixes);
        }
    };
    for (key, value) in map {
        let key = text(&key).unwrap_or_default();
        match key.as_str() {
            "format" => {
                if number(&value) != Some(1.0) {
                    fixes.push(Fix::new("format", "this version knows format 1 only; read it as that"));
                }
            }
            "note" => file.note = text(&value).unwrap_or_default(),
            "maps" => file.maps = pieces(&value, ListKind::Maps, &mut fixes),
            "areas" => file.areas = pieces(&value, ListKind::Areas, &mut fixes),
            "gathered" => file.gathered = pieces(&value, ListKind::Gathered, &mut fixes),
            "rules" => file.rules = pieces(&value, ListKind::Rules, &mut fixes),
            "preview" => preview(&mut file, &value, &mut fixes),
            other => fixes.push(Fix::new(other, "a placement has no such field; left out")),
        }
    }
    (file, fixes)
}

fn preview(file: &mut PlacementFile, value: &Yaml, fixes: &mut Vec<Fix>) {
    let Some(map) = value.as_mapping() else {
        fixes.push(Fix::new("preview", "is not a list of fields; left out"));
        return;
    };
    for (key, value) in map {
        match text(key).unwrap_or_default().as_str() {
            "space" => file.space = text(value).unwrap_or_default(),
            "stand_ins" => {
                for (name, x) in value.as_mapping().into_iter().flatten() {
                    let name = text(name).unwrap_or_default();
                    let stand_in = match (number(x), x.get("noise").and_then(number)) {
                        (Some(v), _) if v.is_finite() => StandIn::Value(v.clamp(0.0, 1.0)),
                        (_, Some(size)) if size.is_finite() => StandIn::Noise(size.max(0.01)),
                        _ => {
                            fixes.push(Fix::new(&format!("preview/stand_ins/{name}"), "should be a number or { noise: size }; left out"));
                            continue;
                        }
                    };
                    file.stand_ins.insert(name, stand_in);
                }
            }
            "things" => {
                for (name, x) in value.as_mapping().into_iter().flatten() {
                    let name = text(name).unwrap_or_default();
                    let mut look = Piece::new(Owner::Look, &name);
                    fill(&mut look, x, &format!("preview/things/{name}"), fixes);
                    file.looks.push(look);
                }
            }
            other => fixes.push(Fix::new(&format!("preview/{other}"), "the preview has no such field; left out")),
        }
    }
}

fn pieces(value: &Yaml, kind: ListKind, fixes: &mut Vec<Fix>) -> Vec<Piece> {
    let Some(list) = value.as_sequence() else {
        if !value.is_null() {
            fixes.push(Fix::new(kind.key(), "should be a list; left out"));
        }
        return vec![];
    };
    if list.len() > MAX_PIECES {
        fixes.push(Fix::new(kind.key(), format!("only the first {MAX_PIECES} were read")));
    }
    let mut out: Vec<Piece> = vec![];
    for (i, item) in list.iter().enumerate().take(MAX_PIECES) {
        let place = format!("{}/{i}", kind.key());
        if !item.is_mapping() {
            fixes.push(Fix::new(&place, "is not a list of fields; left out"));
            continue;
        }
        let id = item
            .get("id")
            .and_then(text)
            .filter(|x| !x.trim().is_empty());
        let owner = match kind {
            ListKind::Maps => {
                let named = item.get("type").and_then(text).unwrap_or_default();
                let Some(x) = MapType::parse(&named) else {
                    fixes.push(Fix::new(&place, format!("there is no map type `{named}`; left out")));
                    continue;
                };
                Owner::Map(x)
            }
            ListKind::Areas => Owner::Area,
            ListKind::Gathered => Owner::Gathered,
            ListKind::Looks => Owner::Look,
            ListKind::Rules => Owner::Rule,
        };
        let base = id.clone().unwrap_or_else(|| {
            let made = format!("{}_{}", owner.word(), i + 1);
            fixes.push(Fix::new(&place, format!("has no id; named {made}")));
            made
        });
        let mut id = base.clone();
        let mut n = 2;
        while out.iter().any(|x| x.id == id) {
            id = format!("{base}_{n}");
            n += 1;
        }
        if id != base {
            fixes.push(Fix::new(&format!("{}/{base}", kind.key()), format!("another one has this id; renamed {id}")));
        }
        let mut piece = Piece::new(owner, &id);
        fill(&mut piece, item, &format!("{}/{id}", kind.key()), fixes);
        out.push(piece);
    }
    out
}

fn fill(piece: &mut Piece, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) {
    let Some(map) = value.as_mapping() else {
        fixes.push(Fix::new(at, "is not a list of fields; left out"));
        return;
    };
    for (key, value) in map {
        let key = text(key).unwrap_or_default();
        let at = format!("{at}/{key}");
        match (key.as_str(), piece.owner) {
            ("id", _) | ("type", Owner::Map(_)) => {}
            ("name", Owner::Rule) => piece.name = text(value).unwrap_or_default(),
            ("on", Owner::Rule) => match value.as_bool() {
                Some(x) => piece.on = x,
                None => fixes.push(Fix::new(&at, "should be true or false; left on")),
            },
            (name, owner) => match field(name, owner) {
                Some(field) => {
                    if let Some(x) = setting(field, value, &at, fixes) {
                        piece.set(name, x);
                    }
                }
                None => fixes.push(Fix::new(&at, format!("a {} has no such field; left out", owner.word()))),
            },
        }
    }
}

// each name of a mapping with what `read` makes of its value; None when one cannot be read
fn named<T>(value: &Yaml, read: impl Fn(&Yaml) -> Option<T>) -> Option<Vec<(String, T)>> {
    value
        .as_mapping()?
        .iter()
        .map(|(k, v)| Some((text(k)?, read(v)?)))
        .collect()
}

fn names(value: &Yaml) -> Option<Vec<String>> {
    match value {
        Yaml::Null => Some(vec![]),
        Yaml::Sequence(list) => list.iter().map(text).collect(),
        // one name alone
        other => text(other).map(|x| vec![x]),
    }
}

fn span(value: &Yaml) -> Option<[f32; 2]> {
    if let Some(x) = number(value) {
        return Some([x, x]);
    }
    numbers(value)?.try_into().ok()
}

fn around(value: &Yaml, at: &str, fixes: &mut Vec<Fix>) -> Option<Vec<Around>> {
    let list = match value {
        Yaml::Null => return Some(vec![]),
        Yaml::Sequence(list) => list.clone(),
        other => vec![other.clone()],
    };
    list.iter()
        .enumerate()
        .map(|(i, x)| {
            if x.is_mapping() {
                let mut piece = Piece::new(Owner::Gathered, "");
                fill(&mut piece, x, &format!("{at}/{i}"), fixes);
                return Some(Around::Own(piece));
            }
            text(x).map(Around::Named)
        })
        .collect()
}

/// The setting `value` gives `field`, put right where it can be. None leaves the default.
pub fn setting(field: &Field, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) -> Option<Setting> {
    let (found, wanted) = match field.kind {
        FieldKind::Number | FieldKind::Whole => (number(value).map(Setting::Number), "a number"),
        FieldKind::Toggle => (value.as_bool().map(Setting::Toggle), "true or false"),
        FieldKind::Choice(names) => {
            let x = text(value).filter(|x| names.contains(&x.as_str()));
            if x.is_none() {
                fixes.push(Fix::new(at, format!("should be one of {}; took the default", names.join(", "))));
                return None;
            }
            (x.map(Setting::Text), "")
        }
        FieldKind::Text | FieldKind::Name(_) | FieldKind::Model => (if value.is_null() { Some(String::new()) } else { text(value) }.map(Setting::Text), "text"),
        FieldKind::Names(_) => (names(value).map(Setting::Names), "a list of names"),
        FieldKind::Span | FieldKind::WholeSpan | FieldKind::Ends => (span(value).map(Setting::Span), "two numbers"),
        FieldKind::Amounts(_) => {
            let found = if value.is_null() {
                Some(vec![])
            } else {
                // names alone count the same
                named(value, number).or_else(|| Some(names(value)?.into_iter().map(|x| (x, 1.0)).collect()))
            };
            (found.map(Setting::Amounts), "a number for each name")
        }
        FieldKind::Needs => (if value.is_null() { Some(vec![]) } else { named(value, span) }.map(Setting::Needs), "[low, high] for each map"),
        FieldKind::Likes => {
            let like = |x: &Yaml| match number(x) {
                Some(at) => Some(Like { at, weight: 1.0 }),
                None => Some(Like {
                    at: x.get("at").map_or(Some(1.0), number)?,
                    weight: x.get("weight").map_or(Some(1.0), number)?,
                }),
            };
            let found = if value.is_null() { Some(vec![]) } else { named(value, |x| if x.is_mapping() || number(x).is_some() { like(x) } else { None }) };
            (found.map(Setting::Likes), "{ at, weight } for each map")
        }
        FieldKind::Curve => {
            let points = value.as_sequence().and_then(|list| {
                list.iter()
                    .map(|p| numbers(p)?.try_into().ok())
                    .collect::<Option<Vec<[f32; 2]>>>()
            });
            (points.map(|x| Setting::Curve(Curve::new(&x))), "a list of [from, to] points")
        }
        FieldKind::Turn => {
            let shape = |key: &str| value.get(key).and_then(text);
            let found = match value.as_str() {
                Some("any") => Some(Turn::Any),
                Some("down_slope") => Some(Turn::DownSlope),
                _ => shape("toward")
                    .map(Turn::Toward)
                    .or_else(|| shape("away").map(Turn::Away)),
            };
            (found.map(Setting::Turn), "any, down_slope, { toward: shape } or { away: shape }")
        }
        FieldKind::At => {
            let found = match value.as_str() {
                Some("anywhere") => Some(At::Anywhere),
                _ => value.get("along").and_then(text).map(At::Along),
            };
            (found.map(Setting::At), "anywhere or { along: shape }")
        }
        FieldKind::Around => (around(value, at, fixes).map(Setting::Around), "a list of gathered pieces"),
        FieldKind::Data => {
            let data: Option<Data> = value.as_mapping().map(|map| {
                map.iter()
                    .filter_map(|(k, v)| Some((text(k)?, v.clone())))
                    .collect()
            });
            (data.map(Setting::Data), "names and values")
        }
        FieldKind::Colour => {
            // six digits that are all numbers are read as a number
            let hex = match value {
                Yaml::Number(x) => x.as_u64().map(|x| format!("{x:06}")),
                other => text(other),
            };
            (
                hex.and_then(|x| Colour::parse(&x))
                    .map(|x| Setting::Colour(Some(x))),
                "a colour such as \"6e5444\"",
            )
        }
    };
    if found.is_none() {
        fixes.push(Fix::new(at, format!("should be {wanted}; took the default")));
    }
    found.map(|x| clamped(field, x, at, fixes))
}

/// `setting` within the field's range; a fix says so when it was not.
pub fn clamped(field: &Field, setting: Setting, at: &str, fixes: &mut Vec<Fix>) -> Setting {
    let whole = matches!(field.kind, FieldKind::Whole | FieldKind::WholeSpan);
    let mut fit = |x: f32| -> f32 {
        let mut y = if x.is_finite() { x.clamp(field.min, field.max) } else { field.min.max(0.0) };
        if whole {
            y = y.round();
        }
        if y != x {
            fixes.push(Fix::new(at, format!("{x} is outside {} to {}{}; made {y}", field.min, field.max, if whole { " in whole numbers" } else { "" })));
        }
        y
    };
    let mut swapped = false;
    let mut order = |[a, b]: [f32; 2]| {
        swapped |= a > b;
        if a > b { [b, a] } else { [a, b] }
    };
    let out = match setting {
        Setting::Number(x) => Setting::Number(fit(x)),
        Setting::Span(x) if field.kind == FieldKind::Ends => Setting::Span(x.map(fit)),
        Setting::Span(x) => Setting::Span(order(x.map(fit))),
        Setting::Amounts(list) => Setting::Amounts(list.into_iter().map(|(n, x)| (n, fit(x))).collect()),
        Setting::Needs(list) => Setting::Needs(
            list.into_iter()
                .map(|(n, x)| (n, order(x.map(&mut fit))))
                .collect(),
        ),
        Setting::Likes(list) => Setting::Likes(
            list.into_iter()
                .map(|(n, x)| (n, Like { at: fit(x.at), weight: fit(x.weight) }))
                .collect(),
        ),
        Setting::Curve(mut x) => {
            x.tidy();
            Setting::Curve(x)
        }
        other => other,
    };
    if swapped {
        fixes.push(Fix::new(at, "the low end was above the high one; swapped"));
    }
    out
}
