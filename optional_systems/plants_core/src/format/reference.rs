//! The field reference in `docs/plants.md`, made from `FIELDS` so the docs cannot leave a field out.
use crate::{FIELDS, Field, FieldDefault, FieldKind, LayerType};

fn default(field: &Field) -> String {
    let list = |x: &[f32]| {
        x.iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    match field.default {
        FieldDefault::Number(x) => x.to_string(),
        FieldDefault::Toggle(x) => x.to_string(),
        FieldDefault::Text("") => "empty".to_string(),
        FieldDefault::Text(x) => format!("`{x}`"),
        FieldDefault::Value(v, 0.0, []) => v.to_string(),
        FieldDefault::Value(v, vary, []) => format!("{v}, vary {vary}"),
        FieldDefault::Value(v, _, curve) => format!("{v}, curve {curve:?}"),
        FieldDefault::Colour(x) => format!("`{x}`"),
        FieldDefault::NoColour | FieldDefault::NoNumber | FieldDefault::NoWeights | FieldDefault::NoSpans => "none".to_string(),
        FieldDefault::Pair(a, b) => format!("`{a}` to `{b}`"),
        FieldDefault::Pairs(pairs) => pairs
            .iter()
            .map(|[a, b]| format!("`{a}` to `{b}`"))
            .collect::<Vec<_>>()
            .join("; "),
        FieldDefault::Colours(x) => x
            .iter()
            .map(|x| format!("`{x}`"))
            .collect::<Vec<_>>()
            .join(", "),
        FieldDefault::Numbers(x) => format!("[{}]", list(x)),
        FieldDefault::Curve(points) => format!("curve {points:?}"),
    }
}

fn range(field: &Field) -> String {
    match field.kind {
        FieldKind::Number | FieldKind::Whole | FieldKind::Ranged | FieldKind::Placed | FieldKind::Along | FieldKind::OptionalNumber | FieldKind::Vector(_) => format!("{} to {}", field.min, field.max),
        FieldKind::Choice(names) => names
            .iter()
            .map(|x| format!("`{x}`"))
            .collect::<Vec<_>>()
            .join(", "),
        FieldKind::ChoiceOrPicture(names) => format!(
            "{}, or a picture's path",
            names
                .iter()
                .map(|x| format!("`{x}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => String::new(),
    }
}

fn layers(field: &Field) -> String {
    if field.applies == 0 {
        return "the plant".to_string();
    }
    LayerType::ALL
        .iter()
        .filter(|x| field.applies & x.bit() != 0)
        .map(|x| x.name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every field as markdown tables, one for each inspector group, with its kind, default, range, units and layers.
pub fn reference() -> String {
    let mut out = String::new();
    let mut groups: Vec<&str> = vec![];
    for field in FIELDS {
        if !groups.contains(&field.group) {
            groups.push(field.group);
        }
    }
    for group in groups {
        out.push_str(&format!("#### {group}\n\n| Field | Kind | Default | Range | Units | On | What it does |\n| --- | --- | --- | --- | --- | --- | --- |\n"));
        for field in FIELDS.iter().filter(|x| x.group == group) {
            let unit = if field.unit.is_empty() { "-" } else { field.unit };
            out.push_str(&format!("| `{}` | {} | {} | {} | {unit} | {} | {} |\n", field.name, field.kind.letter(), default(field), range(field), layers(field), field.help));
        }
        out.push('\n');
    }
    out
}
