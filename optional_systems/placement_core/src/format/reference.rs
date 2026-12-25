//! The field reference in `docs/placement.md`, made from `FIELDS` so the docs cannot leave a field out.
use crate::{FIELDS, Field, FieldDefault, FieldKind, MapType, Owner};

fn default(field: &Field) -> String {
    match (field.default, field.kind) {
        (FieldDefault::Number(x), _) => x.to_string(),
        (FieldDefault::Text(x), _) => format!("`{x}`"),
        (FieldDefault::Span(a, b), _) => format!("[{a}, {b}]"),
        (_, FieldKind::Toggle) => "false".to_string(),
        (_, FieldKind::Turn) => "`any`".to_string(),
        (_, FieldKind::At) => "`anywhere`".to_string(),
        _ => "none".to_string(),
    }
}

fn written(field: &Field) -> String {
    let range = format!("{} to {}", field.min, field.max);
    match field.kind {
        FieldKind::Number => range,
        FieldKind::Whole => format!("whole, {range}"),
        FieldKind::Toggle => "`true` or `false`".to_string(),
        FieldKind::Choice(names) => names
            .iter()
            .map(|x| format!("`{x}`"))
            .collect::<Vec<_>>()
            .join(", "),
        FieldKind::Text => "text".to_string(),
        FieldKind::Name(of) => format!("a {}", of.word()),
        FieldKind::Names(of) => format!("`[{0}, {0}]`", of.word()),
        FieldKind::Span | FieldKind::Ends => format!("`[a, b]`, {range}"),
        FieldKind::WholeSpan => format!("`[a, b]`, whole, {range}"),
        FieldKind::Amounts(of) => format!("`{{ {}: number }}`, {range}", of.word()),
        FieldKind::Needs => "`{ map: [low, high] }`, 0 to 1".to_string(),
        FieldKind::Likes => "`{ map: { at: 1, weight: 0.5 } }`, 0 to 1".to_string(),
        FieldKind::Curve => "`[[0, 0], [1, 1]]`, 0 to 1".to_string(),
        FieldKind::Turn => "`any`, `down_slope`, `{ toward: shape }`, `{ away: shape }`".to_string(),
        FieldKind::At => "`anywhere`, `{ along: shape }`".to_string(),
        FieldKind::Around => "a list of gathered pieces' ids, or their fields".to_string(),
        FieldKind::Data => "`{ name: value }`".to_string(),
        FieldKind::Colour => "`\"6e5444\"`".to_string(),
        FieldKind::Model => "a path in assets".to_string(),
    }
}

/// Every field as markdown tables: one for the maps, and one each for rules, areas, gathered pieces and preview looks.
pub fn reference() -> String {
    let maps = MapType::ALL.map(Owner::Map);
    let mut out = String::new();
    for (title, owners) in [("Maps", &maps[..]), ("Rules", &[Owner::Rule]), ("Areas", &[Owner::Area]), ("Gathered pieces", &[Owner::Gathered]), ("Preview looks of things", &[Owner::Look])] {
        out.push_str(&format!("### {title}\n\n| Field | On | Default | How it is written | Units | What it does |\n| --- | --- | --- | --- | --- | --- |\n"));
        for field in FIELDS.iter().filter(|x| owners.iter().any(|o| x.takes(*o))) {
            let on: Vec<&str> = owners
                .iter()
                .filter(|o| field.takes(**o))
                .map(|o| o.word())
                .collect();
            let on = if on.len() == maps.len() { "every map".to_string() } else { on.join(", ") };
            let unit = if field.unit.is_empty() { "-" } else { field.unit };
            out.push_str(&format!("| `{}` | {on} | {} | {} | {unit} | {} |\n", field.name, default(field), written(field), field.help));
        }
        out.push('\n');
    }
    out
}
