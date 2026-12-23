use crate::FieldState;
use serde_json::Value;

/// A field that takes a new value.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EditableField {
    pub component: String,
    pub field: String,
    /// The only values it takes; empty when it takes any of its kind.
    pub options: Vec<String>,
}

impl EditableField {
    /// Finds the fields that take edits by trying: most setters ignore some fields, and many ignore all of them.
    /// `try_edit` has to set a field on a copy and return the copy's fields; `options` lists the values a field is limited to.
    pub fn find(component: &str, fields: &[FieldState], options: impl Fn(&str) -> &'static [&'static str], try_edit: impl Fn(&str, &str) -> Vec<FieldState>) -> Vec<EditableField> {
        fields
            .iter()
            .filter_map(|field| {
                let name = &field.field_name;
                let options = options(name);
                let takes_edits = || {
                    other_values(&field.data).iter().any(|value| {
                        try_edit(name, value)
                            .iter()
                            .any(|after| after.field_name == *name && after.data != field.data)
                    })
                };
                (!options.is_empty() || takes_edits()).then(|| EditableField {
                    component: component.to_string(),
                    field: name.clone(),
                    options: options.iter().map(|x| x.to_string()).collect(),
                })
            })
            .collect()
    }
}

// a few values that differ from this one, since a setter may clamp or refuse any single one
fn other_values(value: &Value) -> Vec<String> {
    let nudged = |n: f64| [n + 1.0, n - 1.0, n * 0.5 + 0.1];
    match value {
        Value::Bool(on) => vec![(!on).to_string()],
        Value::Number(n) => nudged(n.as_f64().unwrap_or_default())
            .iter()
            .map(|n| n.to_string())
            .collect(),
        Value::String(text) if text.starts_with('#') => vec!["#102030".to_string(), "#a0b0c0".to_string()],
        Value::String(text) => vec![format!("{}x", text), "1".to_string()],
        Value::Object(map) => {
            let part = |key: &str| map.get(key).and_then(|x| x.as_f64());
            let tuple = |keys: &[&str]| -> Option<Vec<f64>> {
                (keys.len() == map.len())
                    .then(|| keys.iter().map(|key| part(key)).collect())
                    .flatten()
            };
            // a rotation is written as three angles
            if tuple(&["x", "y", "z", "w"]).is_some() {
                return vec!["(10, 20, 30)".to_string(), "(40, 0, 0)".to_string()];
            }
            let Some(numbers) = tuple(&["r", "g", "b", "a"])
                .or_else(|| tuple(&["x", "y", "z"]))
                .or_else(|| tuple(&["x", "y"]))
            else {
                return vec![];
            };
            (0..3)
                .map(|i| {
                    let parts: Vec<String> = numbers.iter().map(|n| nudged(*n)[i].to_string()).collect();
                    format!("({})", parts.join(", "))
                })
                .collect()
        }
        // an unset field may take a number, such as an asset's id
        Value::Null => vec!["1".to_string()],
        Value::Array(_) => vec![],
    }
}
