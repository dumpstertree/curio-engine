use curio_core::{Color, Quaternion, Vector3};
use serde_json::Value;

/// A field's value in the form the inspector shows and edits it.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    /// x, y, z and w, as many as there are.
    Vector(Vec<f64>),
    /// Red, green, blue and alpha from 0 to 1. `hex` when the game writes it as `#rrggbbaa`.
    Color {
        rgba: [f32; 4],
        hex: bool,
    },
    /// Degrees around x, y and z, which is how a rotation is written; the game keeps a quaternion.
    Rotation(Vec<f64>),
    List(Vec<FieldValue>),
    Map(Vec<(String, FieldValue)>),
}

impl FieldValue {
    pub fn from_json(json: &Value) -> FieldValue {
        match json {
            Value::Null => FieldValue::None,
            Value::Bool(on) => FieldValue::Bool(*on),
            Value::Number(n) => n
                .as_i64()
                .map(FieldValue::Int)
                .unwrap_or_else(|| FieldValue::Float(n.as_f64().unwrap_or_default())),
            Value::String(text) => match text.parse::<Color>() {
                Ok(color) if text.starts_with('#') => FieldValue::Color {
                    rgba: [color.as_r_01(), color.as_g_01(), color.as_b_01(), color.as_a_01()],
                    hex: true,
                },
                _ => FieldValue::Text(text.clone()),
            },
            Value::Array(items) => FieldValue::List(items.iter().map(FieldValue::from_json).collect()),
            Value::Object(map) => {
                // the keys come sorted, so the parts are looked up by name
                let parts = |keys: &[&str]| -> Option<Vec<f64>> {
                    (keys.len() == map.len())
                        .then(|| keys.iter().map(|key| map.get(*key)?.as_f64()).collect())
                        .flatten()
                };
                if let Some(q) = parts(&["x", "y", "z", "w"]) {
                    let [x, y, z, w] = [q[0], q[1], q[2], q[3]].map(|n| n as f32);
                    let euler = Quaternion { x, y, z, w }.to_euler();
                    return FieldValue::Rotation([euler.x, euler.y, euler.z].map(f64::from).to_vec());
                }
                if let Some(c) = parts(&["r", "g", "b", "a"]) {
                    return FieldValue::Color {
                        rgba: [c[0], c[1], c[2], c[3]].map(|n| n as f32),
                        hex: false,
                    };
                }
                if let Some(vector) = parts(&["x", "y", "z"]).or_else(|| parts(&["x", "y"])) {
                    return FieldValue::Vector(vector);
                }
                FieldValue::Map(
                    map.iter()
                        .map(|(key, value)| (key.clone(), FieldValue::from_json(value)))
                        .collect(),
                )
            }
        }
    }

    /// The value as a composition would write it, which is what the game's setters read. None for one that cannot be written.
    pub fn to_text(&self) -> Option<String> {
        // the engine keeps f32, whose shortest form has none of the noise of the f64 it came as
        let short = |n: &f64| (*n as f32).to_string();
        let tuple = |numbers: &[f64]| format!("({})", numbers.iter().map(short).collect::<Vec<_>>().join(", "));
        match self {
            FieldValue::Bool(on) => Some(on.to_string()),
            FieldValue::Int(n) => Some(n.to_string()),
            FieldValue::Float(n) => Some(short(n)),
            FieldValue::Text(text) => Some(text.clone()),
            FieldValue::Vector(numbers) | FieldValue::Rotation(numbers) => Some(tuple(numbers)),
            FieldValue::Color { rgba, hex: true } => {
                let [r, g, b, a] = rgba.map(|n| (n.clamp(0.0, 1.0) * 255.0).round() as u8);
                Some(format!("#{r:02x}{g:02x}{b:02x}{a:02x}"))
            }
            FieldValue::Color { rgba, hex: false } => Some(tuple(&rgba.map(f64::from))),
            FieldValue::None | FieldValue::List(_) | FieldValue::Map(_) => None,
        }
    }

    /// Whether both are rotations that turn an object the same way, whatever their angles.
    pub fn is_same_rotation(&self, other: &FieldValue) -> bool {
        let (FieldValue::Rotation(a), FieldValue::Rotation(b)) = (self, other) else { return false };
        let [a, b] = [a, b].map(|n| Quaternion::from_euler(Vector3::new(n[0] as f32, n[1] as f32, n[2] as f32)));
        // q and -q are the same turn
        (a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w).abs() > 0.999_999
    }

    /// Text that holds a value of its own, such as a collider's shape in JSON, opened up for reading.
    pub fn unpacked(self) -> FieldValue {
        let FieldValue::Text(text) = &self else { return self };
        if let Ok(vector) = text.parse::<Vector3>() {
            return FieldValue::Vector([vector.x, vector.y, vector.z].map(f64::from).to_vec());
        }
        match serde_json::from_str::<Value>(text) {
            Ok(json) if json.is_object() || json.is_array() => FieldValue::from_json(&json),
            _ => self,
        }
    }
}
