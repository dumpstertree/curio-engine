//! Reading a `.space` file. What cannot be read falls back and is reported as a `Fix`.
use crate::format::yaml::{number, numbers, root, text};
use crate::{Fix, Shape, Space};
use serde_yaml::Value as Yaml;

pub fn read(source: &str) -> (Space, Vec<Fix>) {
    let mut fixes = vec![];
    let map = match root(source) {
        Ok(map) => map,
        Err(e) => {
            fixes.push(Fix::new("", format!("{e}; started from an empty space")));
            return (Space::new(20, 20, 1.0), fixes);
        }
    };
    let get = |name: &str| map.get(Yaml::String(name.to_string()));
    let mut size = |name: &str| {
        let Some(value) = get(name) else {
            fixes.push(Fix::new(name, "is missing; made 20"));
            return 20;
        };
        match number(value).filter(|x| *x >= 1.0 && x.is_finite()) {
            Some(x) => x.min(Space::MOST_SQUARES as f32) as usize,
            None => {
                fixes.push(Fix::new(name, "should be a whole number above 0; made 20"));
                20
            }
        }
    };
    let (mut width, mut depth) = (size("width"), size("depth"));
    if width.saturating_mul(depth) > Space::MOST_SQUARES {
        width = width.min(2000);
        depth = depth.min(Space::MOST_SQUARES / width);
        fixes.push(Fix::new("", format!("more than {} squares; cut to {width} by {depth}", Space::MOST_SQUARES)));
    }
    let mut space = Space::new(width, depth, 1.0);
    for (key, value) in &map {
        let name = text(key).unwrap_or_default();
        match name.as_str() {
            "format" | "width" | "depth" => {}
            "square" => match number(value) {
                Some(x) => space.square = x,
                None => fixes.push(Fix::new("square", "should be a number; made 1")),
            },
            "origin" => match list(value).and_then(|x| x.try_into().ok()) {
                Some(x) => space.origin = x,
                None => fixes.push(Fix::new("origin", "should be two numbers; made 0, 0")),
            },
            "open" => {
                if let Some(x) = marks(&space, value, "open", &mut fixes) {
                    space.open = x;
                }
            }
            "height" => space.height = rows(&space, value, "height", &mut fixes),
            "tags" | "maps" | "shapes" => {
                let Some(map) = value.as_mapping() else {
                    fixes.push(Fix::new(&name, "should be named fields; left out"));
                    continue;
                };
                for (key, value) in map {
                    let id = text(key).unwrap_or_default();
                    let at = format!("{name}/{id}");
                    match name.as_str() {
                        "tags" => {
                            if let Some(x) = marks(&space, value, &at, &mut fixes) {
                                space.tags.insert(id, x);
                            }
                        }
                        "maps" => {
                            if let Some(x) = rows(&space, value, &at, &mut fixes) {
                                space.maps.insert(id, x);
                            }
                        }
                        _ => space.add_shape(shape(&id, value, &at, &mut fixes)),
                    }
                }
            }
            other => fixes.push(Fix::new(other, "a space has no such field; left out")),
        }
    }
    let (checked, more) = space.checked();
    fixes.extend(more);
    (checked.into_owned(), fixes)
}

// numbers as a list, or as text with spaces between them
fn list(value: &Yaml) -> Option<Vec<f32>> {
    match value {
        Yaml::String(x) => x.split_whitespace().map(|x| x.parse().ok()).collect(),
        Yaml::Number(_) => Some(vec![number(value)?]),
        other => numbers(other),
    }
}

fn marks(space: &Space, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) -> Option<Vec<bool>> {
    let rows: Option<Vec<&str>> = value
        .as_sequence()
        .and_then(|x| x.iter().map(Yaml::as_str).collect());
    let Some(rows) = rows else {
        fixes.push(Fix::new(at, "should be a line of # and . for each row; left out"));
        return None;
    };
    if rows.len() != space.depth || rows.iter().any(|x| x.chars().count() != space.width) {
        fixes.push(Fix::new(at, format!("is not {} rows of {}; what is missing is .", space.depth, space.width)));
    }
    let mut out = vec![false; space.squares()];
    for (v, row) in rows.iter().enumerate().take(space.depth) {
        for (u, mark) in row.chars().enumerate().take(space.width) {
            out[v * space.width + u] = mark == '#';
        }
    }
    Some(out)
}

fn rows(space: &Space, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) -> Option<Vec<f32>> {
    let rows: Option<Vec<Vec<f32>>> = value
        .as_sequence()
        .and_then(|x| x.iter().map(list).collect());
    let Some(rows) = rows else {
        fixes.push(Fix::new(at, "should be a line of numbers for each row; left out"));
        return None;
    };
    if rows.len() != space.depth || rows.iter().any(|x| x.len() != space.width) {
        fixes.push(Fix::new(at, format!("is not {} rows of {}; what is missing is 0", space.depth, space.width)));
    }
    let mut out = vec![0.0; space.squares()];
    for (v, row) in rows.iter().enumerate().take(space.depth) {
        for (u, x) in row.iter().enumerate().take(space.width) {
            out[v * space.width + u] = *x;
        }
    }
    Some(out)
}

fn shape(name: &str, value: &Yaml, at: &str, fixes: &mut Vec<Fix>) -> Shape {
    let mut shape = Shape::new(name);
    let mut wrong = |what: &str| fixes.push(Fix::new(&format!("{at}/{what}"), "could not be read; left out"));
    let items = |key: &str| {
        value
            .get(key)
            .map(|x| x.as_sequence().cloned().unwrap_or(vec![Yaml::Null]))
            .unwrap_or_default()
    };
    for item in items("points") {
        match list(&item).as_deref() {
            Some([x, z]) => shape.points.push([*x, *z, 0.0]),
            Some([x, z, radius]) => shape.points.push([*x, *z, *radius]),
            _ => wrong("points"),
        }
    }
    let corners = |x: &Yaml| -> Option<Vec<[f32; 2]>> {
        x.as_sequence()?
            .iter()
            .map(|p| list(p)?.try_into().ok())
            .collect()
    };
    for (key, out) in [("lines", &mut shape.lines), ("areas", &mut shape.areas)] {
        for item in items(key) {
            match corners(&item) {
                Some(x) => out.push(x),
                None => wrong(key),
            }
        }
    }
    shape
}
