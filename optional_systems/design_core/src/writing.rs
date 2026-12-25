//! Writing the values of a design file.
use crate::{Colour, Setting};
use serde_yaml::{Mapping, Value as Yaml};

pub fn key(name: &str) -> Yaml {
    Yaml::String(name.to_string())
}

/// Rounded to what an artist can tell apart, so a file does not fill with float noise.
pub fn number(x: f32) -> Yaml {
    let rounded = (x as f64 * 10000.0).round() / 10000.0;
    if rounded.fract() == 0.0 && rounded.abs() < 1e9 { Yaml::Number((rounded as i64).into()) } else { Yaml::Number(rounded.into()) }
}

pub fn points(list: &[[f32; 2]]) -> Yaml {
    Yaml::Sequence(
        list.iter()
            .map(|p| Yaml::Sequence(vec![number(p[0]), number(p[1])]))
            .collect(),
    )
}

/// `setting`, a varying number's curve under the key `along`.
pub fn setting(setting: &Setting, along: &str) -> Yaml {
    let colour = |x: &Colour| Yaml::String(x.hex());
    let pair = |x: &[Colour; 2]| Yaml::Sequence(vec![colour(&x[0]), colour(&x[1])]);
    match setting {
        Setting::Number(x) => number(*x),
        Setting::Toggle(x) => Yaml::Bool(*x),
        Setting::Text(x) => Yaml::String(x.clone()),
        Setting::Value(v) if v.vary == 0.0 && v.along.points.is_empty() && v.by.is_empty() => number(v.value),
        Setting::Value(v) => {
            let mut map = Mapping::new();
            map.insert(key("value"), number(v.value));
            if v.vary != 0.0 {
                map.insert(key("vary"), number(v.vary));
            }
            if !v.along.points.is_empty() {
                map.insert(key(along), points(&v.along.points));
            }
            if !v.by.is_empty() {
                map.insert(key("by"), Yaml::String(v.by.clone()));
            }
            Yaml::Mapping(map)
        }
        Setting::Colour(Some(x)) => colour(x),
        Setting::Colour(None) | Setting::Maybe(None) => Yaml::String("none".to_string()),
        Setting::Maybe(Some(x)) => number(*x),
        Setting::Pair(x) => pair(x),
        Setting::Pairs(list) => Yaml::Sequence(list.iter().map(pair).collect()),
        Setting::Colours(list) => Yaml::Sequence(list.iter().map(colour).collect()),
        Setting::Numbers(list) => Yaml::Sequence(list.iter().map(|x| number(*x)).collect()),
        Setting::Curve(c) => points(&c.points),
        Setting::Weights(list) => Yaml::Mapping(
            list.iter()
                .map(|(name, weight)| (key(name), number(*weight)))
                .collect(),
        ),
        Setting::Spans(list) => Yaml::Mapping(
            list.iter()
                .map(|(name, x)| (key(name), Yaml::Sequence(vec![number(x[0]), number(x[1])])))
                .collect(),
        ),
    }
}
