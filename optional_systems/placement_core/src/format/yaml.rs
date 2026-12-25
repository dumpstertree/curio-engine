//! Small helpers for reading and writing YAML, shared by both formats.
use serde_yaml::{Mapping, Value as Yaml};

pub fn key(name: &str) -> Yaml {
    Yaml::String(name.to_string())
}

pub fn text(value: &Yaml) -> Option<String> {
    match value {
        Yaml::String(x) => Some(x.clone()),
        Yaml::Number(x) => Some(x.to_string()),
        Yaml::Bool(x) => Some(x.to_string()),
        _ => None,
    }
}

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

/// A number as short as reads back the same.
pub fn exact(x: f32) -> Yaml {
    if x.fract() == 0.0 && x.abs() < 1e9 {
        Yaml::Number((x as i64).into())
    } else {
        Yaml::Number(x.to_string().parse::<f64>().unwrap_or(x as f64).into())
    }
}

/// A value of a rule's `data` as text to edit; `read_data` reads it back.
pub fn data_text(value: &Yaml) -> String {
    serde_yaml::to_string(value)
        .unwrap_or_default()
        .trim_end()
        .to_string()
}

/// What the text says, or none when it is not YAML.
pub fn read_data(text: &str) -> Option<Yaml> {
    serde_yaml::from_str(text).ok()
}

/// Reads text into its named fields. An error says what was wrong; no text is no fields.
pub fn root(text: &str) -> Result<Mapping, String> {
    if text.trim().is_empty() {
        return Ok(Mapping::new());
    }
    match serde_yaml::from_str::<Yaml>(text) {
        Ok(Yaml::Mapping(map)) => Ok(map),
        Ok(Yaml::Null) => Ok(Mapping::new()),
        Ok(_) => Err("the file is not a list of fields".to_string()),
        Err(e) => Err(format!("the file is not YAML ({e})")),
    }
}
