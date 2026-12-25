//! Writing a `.pile` file: the pile's fields in the order of `FIELDS`, then its levels and pieces.
use crate::{Level, Owner, PieceFile, PileFile, fields_of};
use design_core::writing::{key, number, setting as yaml_of};
use serde_yaml::{Mapping, Value as Yaml};

pub fn write(pile: &PileFile) -> String {
    let mut root = Mapping::new();
    root.insert(key("format"), Yaml::Number(1.into()));
    for field in fields_of(Owner::Pile).filter(|x| x.name != "format") {
        let Some(setting) = pile.settings.get(field.name) else { continue };
        let value = yaml_of(setting, "out");
        match field.name.split_once('.') {
            Some((group, name)) => {
                let group = root
                    .entry(key(group))
                    .or_insert(Yaml::Mapping(Mapping::new()));
                if let Yaml::Mapping(map) = group {
                    map.insert(key(name), value);
                }
            }
            None => {
                root.insert(key(field.name), value);
            }
        }
    }
    if pile.levels != Level::defaults() {
        let levels = pile.levels.iter().map(|x| {
            let mut map = Mapping::new();
            map.insert(key("from"), number(x.from));
            map.insert(key("keep"), number(x.keep));
            map.insert(key("detail"), number(x.detail));
            map.insert(key("casts_shadows"), Yaml::Bool(x.casts_shadows));
            Yaml::Mapping(map)
        });
        root.insert(key("levels"), Yaml::Sequence(levels.collect()));
    }
    root.insert(key("pieces"), Yaml::Sequence(pile.pieces.iter().map(piece).collect()));
    serde_yaml::to_string(&Yaml::Mapping(root)).unwrap_or_default()
}

fn piece(x: &PieceFile) -> Yaml {
    let mut map = Mapping::new();
    map.insert(key("id"), Yaml::String(x.id.clone()));
    if !x.name.is_empty() {
        map.insert(key("name"), Yaml::String(x.name.clone()));
    }
    if !x.on {
        map.insert(key("on"), Yaml::Bool(false));
    }
    map.insert(key("shape"), Yaml::String(x.shape.name().to_string()));
    for field in fields_of(x.owner()) {
        if let Some(setting) = x.settings.get(field.name) {
            map.insert(key(field.name), yaml_of(setting, "out"));
        }
    }
    if !x.parts.is_empty() {
        map.insert(key("parts"), Yaml::Sequence(x.parts.iter().map(piece).collect()));
    }
    Yaml::Mapping(map)
}
