//! Reading the values of a design file. None where the YAML is not what was asked for.
use crate::{Colour, Curve, Value};
use serde_yaml::Value as Yaml;

pub fn number(value: &Yaml) -> Option<f32> {
    match value {
        Yaml::Number(x) => x.as_f64().map(|x| x as f32),
        Yaml::String(x) => x.trim().parse().ok(),
        _ => None,
    }
}

pub fn numbers(value: &Yaml) -> Option<Vec<f32>> {
    value.as_sequence()?.iter().map(number).collect()
}

/// A number alone, or `{ value, vary }` and a curve under the key `along`.
pub fn varying(value: &Yaml, along: &str) -> Option<Value> {
    if let Some(x) = number(value) {
        return Some(Value::plain(x));
    }
    let map = value.as_mapping()?;
    let get = |key: &str| map.get(Yaml::String(key.to_string()));
    let along = match get(along) {
        Some(x) => curve(x)?,
        None => Curve::flat(),
    };
    Some(Value::new(get("value").and_then(number)?, get("vary").map_or(Some(0.0), number)?, along))
}

pub fn curve(value: &Yaml) -> Option<Curve> {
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

pub fn colour(value: &Yaml) -> Option<Colour> {
    match value {
        Yaml::String(x) => Colour::parse(x),
        // six digits that are all numbers are read as a number
        Yaml::Number(x) => Colour::parse(&format!("{:06}", x.as_u64()?)),
        _ => None,
    }
}

pub fn pair(value: &Yaml) -> Option<[Colour; 2]> {
    match value.as_sequence()?.as_slice() {
        [a, b] => Some([colour(a)?, colour(b)?]),
        [a] => colour(a).map(|x| [x, x]),
        _ => None,
    }
}
