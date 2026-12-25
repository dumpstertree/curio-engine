//! The field reference in `docs/covers.md`, made from `FIELDS` so the docs cannot leave a field out.
use crate::{ElementType, FIELDS, Field, FieldDefault, FieldKind, Owner};

fn default(field: &Field) -> String {
    match field.default {
        FieldDefault::Number(x) => x.to_string(),
        FieldDefault::Toggle(x) => x.to_string(),
        FieldDefault::Text("") => "empty".to_string(),
        FieldDefault::Text(x) | FieldDefault::Colour(x) => format!("`{x}`"),
        FieldDefault::Value(v, 0.0, _) => v.to_string(),
        FieldDefault::Value(v, vary, _) => format!("{v}, vary {vary}"),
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
        FieldDefault::Numbers(x) => format!("{x:?}"),
        FieldDefault::Curve(points) => format!("{points:?}"),
        FieldDefault::NoColour | FieldDefault::NoNumber | FieldDefault::NoWeights | FieldDefault::NoSpans => "none".to_string(),
    }
}

fn range(field: &Field) -> String {
    match field.kind {
        FieldKind::ChoiceOrPath(list) => {
            let names: Vec<String> = list.iter().map(|x| format!("`{x}`")).collect();
            format!("{}, or a path", names.join(", "))
        }
        _ if field.min < field.max || field.kind == FieldKind::Whole => format!("{} to {}", field.min, field.max),
        _ => String::new(),
    }
}

fn on(field: &Field) -> String {
    if field.takes(Owner::Cover) {
        return "the cover".to_string();
    }
    if field.takes(Owner::Pattern) {
        return "a field".to_string();
    }
    let taken: Vec<&str> = ElementType::ALL
        .into_iter()
        .filter(|x| field.takes(Owner::Layer(*x)))
        .map(ElementType::name)
        .collect();
    if taken.len() == ElementType::ALL.len() { "all layers".to_string() } else { format!("{} layers", taken.join(", ")) }
}

/// Every field as markdown tables, one for each inspector group, with its kind, default, range and units.
pub fn reference() -> String {
    let mut out = String::new();
    let mut groups: Vec<&str> = vec![];
    for field in FIELDS {
        if !groups.contains(&field.group) {
            groups.push(field.group);
        }
    }
    for group in groups {
        out.push_str(&format!("#### {group}\n\n| Field | Takes | Default | Range | Units | On | What it does |\n| --- | --- | --- | --- | --- | --- | --- |\n"));
        for field in FIELDS.iter().filter(|x| x.group == group) {
            let unit = if field.unit.is_empty() { "-" } else { field.unit };
            out.push_str(&format!("| `{}` | {} | {} | {} | {unit} | {} | {} |\n", field.name, field.kind.title(), default(field), range(field), on(field), field.help));
        }
        out.push('\n');
    }
    out
}
