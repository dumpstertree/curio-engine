//! The field reference in `docs/surfaces.md`, made from `FIELDS` so the docs cannot leave a field out.
use crate::{FIELDS, Field, FieldDefault, FieldKind, LayerType, Owner};

fn default(field: &Field) -> String {
    match field.default {
        FieldDefault::Number(x) => x.to_string(),
        FieldDefault::Toggle(x) => x.to_string(),
        FieldDefault::Text("") => "empty".to_string(),
        FieldDefault::Text(x) | FieldDefault::Colour(x) => format!("`{x}`"),
        FieldDefault::Colours(list) => list
            .iter()
            .map(|x| format!("`{x}`"))
            .collect::<Vec<_>>()
            .join(", "),
        FieldDefault::Numbers(x) => format!("{x:?}"),
        FieldDefault::Curve([]) => "1 throughout".to_string(),
        FieldDefault::Curve(points) => format!("{points:?}"),
        _ => "none".to_string(),
    }
}

fn range(field: &Field) -> String {
    match field.kind {
        FieldKind::Choice(list) => list
            .iter()
            .map(|x| format!("`{x}`"))
            .collect::<Vec<_>>()
            .join(", "),
        _ if field.min < field.max || field.kind == FieldKind::Whole => format!("{} to {}", field.min, field.max),
        _ => String::new(),
    }
}

fn on(field: &Field) -> String {
    for (owner, title) in [(Owner::Surface, "the surface"), (Owner::Base, "`base`"), (Owner::Pattern, "`pattern`")] {
        if field.takes(owner) {
            return title.to_string();
        }
    }
    let taken: Vec<&str> = LayerType::ALL
        .into_iter()
        .filter(|x| field.takes(Owner::Layer(*x)))
        .map(LayerType::name)
        .collect();
    if taken.len() == LayerType::ALL.len() { "all layers".to_string() } else { format!("{} layers", taken.join(", ")) }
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
