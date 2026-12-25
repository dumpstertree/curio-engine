//! The field reference in `docs/piles.md`, made from `FIELDS` so the docs cannot leave a field out.
use crate::{FIELDS, Field, FieldDefault, FieldKind, Owner};

fn names(list: &[&str]) -> String {
    list.iter()
        .map(|x| format!("`{x}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn default(field: &Field) -> String {
    match field.default {
        FieldDefault::Number(x) => x.to_string(),
        FieldDefault::Toggle(x) => x.to_string(),
        FieldDefault::Text("") => "empty".to_string(),
        FieldDefault::Text(x) => format!("`{x}`"),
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
        FieldDefault::Curve([]) => "flat".to_string(),
        FieldDefault::Curve(points) => format!("{points:?}"),
        FieldDefault::Colour(x) => format!("`{x}`"),
        FieldDefault::NoColour | FieldDefault::NoNumber | FieldDefault::NoWeights | FieldDefault::NoSpans => "none".to_string(),
    }
}

fn range(field: &Field) -> String {
    match field.kind {
        FieldKind::Choice(list) => names(list),
        FieldKind::ChoiceOrCurve(list) => format!("{}, or a curve from {} to {}", names(list), field.min, field.max),
        _ if field.min < field.max || field.kind == FieldKind::Whole => format!("{} to {}", field.min, field.max),
        _ => String::new(),
    }
}

fn on(field: &Field) -> String {
    let owners = Owner::all();
    let of = |part: bool| {
        let all: Vec<&Owner> = owners
            .iter()
            .filter(|x| matches!(x, Owner::Part(_)) == part && **x != Owner::Pile)
            .collect();
        let taken: Vec<&str> = all
            .iter()
            .filter(|x| field.takes(***x))
            .map(|x| match x {
                Owner::Piece(s) | Owner::Part(s) => s.name(),
                Owner::Pile => "",
            })
            .collect();
        let what = if part { "parts" } else { "pieces" };
        match taken.len() {
            0 => None,
            n if n == all.len() => Some(format!("all {what}")),
            _ => Some(format!("{} {what}", taken.join(", "))),
        }
    };
    if field.takes(Owner::Pile) {
        return "the pile".to_string();
    }
    [of(false), of(true)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("; ")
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
