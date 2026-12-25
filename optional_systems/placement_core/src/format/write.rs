//! Writing a `.placement` file: the maps, areas, gathered pieces and rules, then the preview's settings.
use crate::format::yaml::{exact, key};
use crate::{Around, At, FIELDS, ListKind, Owner, Piece, PlacementFile, Setting, StandIn, Turn};
use serde_yaml::{Mapping, Value as Yaml};

pub fn write(file: &PlacementFile) -> String {
    let mut root = Mapping::new();
    root.insert(key("format"), Yaml::Number(1.into()));
    if !file.note.is_empty() {
        root.insert(key("note"), Yaml::String(file.note.clone()));
    }
    for kind in [ListKind::Maps, ListKind::Areas, ListKind::Gathered, ListKind::Rules] {
        let list = file.list(kind);
        if !list.is_empty() || kind == ListKind::Rules {
            root.insert(key(kind.key()), Yaml::Sequence(list.iter().map(|x| Yaml::Mapping(piece(x))).collect()));
        }
    }
    let mut preview = Mapping::new();
    if !file.space.is_empty() {
        preview.insert(key("space"), Yaml::String(file.space.clone()));
    }
    if !file.stand_ins.is_empty() {
        let stand_ins = file.stand_ins.iter().map(|(name, x)| {
            let x = match x {
                StandIn::Value(x) => number(*x),
                StandIn::Noise(size) => Yaml::Mapping([(key("noise"), number(*size))].into_iter().collect()),
            };
            (key(name), x)
        });
        preview.insert(key("stand_ins"), Yaml::Mapping(stand_ins.collect()));
    }
    let looks: Mapping = file
        .looks
        .iter()
        .filter(|x| !x.settings.is_empty())
        .map(|x| (key(&x.id), Yaml::Mapping(piece(x))))
        .collect();
    if !looks.is_empty() {
        preview.insert(key("things"), Yaml::Mapping(looks));
    }
    if !preview.is_empty() {
        root.insert(key("preview"), Yaml::Mapping(preview));
    }
    serde_yaml::to_string(&Yaml::Mapping(root)).unwrap_or_default()
}

fn piece(piece: &Piece) -> Mapping {
    let mut map = Mapping::new();
    if piece.owner != Owner::Look && !piece.id.is_empty() {
        map.insert(key("id"), Yaml::String(piece.id.clone()));
    }
    if let Owner::Map(x) = piece.owner {
        map.insert(key("type"), key(x.name()));
    }
    if !piece.name.is_empty() {
        map.insert(key("name"), Yaml::String(piece.name.clone()));
    }
    if !piece.on {
        map.insert(key("on"), Yaml::Bool(false));
    }
    for field in FIELDS.iter().filter(|x| x.takes(piece.owner)) {
        if let Some(setting) = piece.settings.get(field.name) {
            map.insert(key(field.name), yaml(setting));
        }
    }
    map
}

/// Rounded to what a designer can tell apart, so a file does not fill with float noise.
fn number(x: f32) -> Yaml {
    exact(((x as f64 * 10000.0).round() / 10000.0) as f32)
}

fn list(x: &[f32]) -> Yaml {
    Yaml::Sequence(x.iter().map(|x| number(*x)).collect())
}

fn one(name: &str, value: &str) -> Yaml {
    Yaml::Mapping([(key(name), key(value))].into_iter().collect())
}

fn yaml(setting: &Setting) -> Yaml {
    match setting {
        Setting::Number(x) => number(*x),
        Setting::Toggle(x) => Yaml::Bool(*x),
        Setting::Text(x) => key(x),
        Setting::Names(x) => Yaml::Sequence(x.iter().map(|x| key(x)).collect()),
        Setting::Span(x) => list(x),
        Setting::Amounts(x) => Yaml::Mapping(x.iter().map(|(n, x)| (key(n), number(*x))).collect()),
        Setting::Needs(x) => Yaml::Mapping(x.iter().map(|(n, x)| (key(n), list(x))).collect()),
        Setting::Likes(x) => Yaml::Mapping(
            x.iter()
                .map(|(n, x)| {
                    (
                        key(n),
                        Yaml::Mapping(
                            [(key("at"), number(x.at)), (key("weight"), number(x.weight))]
                                .into_iter()
                                .collect(),
                        ),
                    )
                })
                .collect(),
        ),
        Setting::Curve(x) => Yaml::Sequence(x.points.iter().map(|p| list(p)).collect()),
        Setting::Turn(Turn::Any) => key("any"),
        Setting::Turn(Turn::DownSlope) => key("down_slope"),
        Setting::Turn(Turn::Toward(x)) => one("toward", x),
        Setting::Turn(Turn::Away(x)) => one("away", x),
        Setting::At(At::Anywhere) => key("anywhere"),
        Setting::At(At::Along(x)) => one("along", x),
        Setting::Around(x) => Yaml::Sequence(
            x.iter()
                .map(|x| match x {
                    Around::Named(x) => key(x),
                    Around::Own(x) => Yaml::Mapping(piece(x)),
                })
                .collect(),
        ),
        Setting::Data(x) => Yaml::Mapping(x.iter().map(|(n, x)| (key(n), x.clone())).collect()),
        Setting::Colour(x) => x.map_or(Yaml::Null, |x| Yaml::String(x.hex())),
    }
}
