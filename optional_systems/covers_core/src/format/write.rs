//! Writing a `.cover` file: the cover's fields in the order of `FIELDS`, then its patterns, maps and layers.
use crate::{CoverFile, FieldKind, Owner, PartFile, Setting, fields_of};
use design_core::writing::{key, number, setting as yaml_of};
use serde_yaml::{Mapping, Value as Yaml};
use std::collections::BTreeMap;

pub fn write(cover: &CoverFile) -> String {
    let mut root = Mapping::new();
    root.insert(key("format"), Yaml::Number(1.into()));
    fill(&mut root, Owner::Cover, &cover.settings);
    if !cover.patterns.is_empty() {
        let patterns = cover.patterns.iter().map(|x| {
            let mut map = Mapping::new();
            fill(&mut map, Owner::Pattern, &x.settings);
            (key(&x.id), Yaml::Mapping(map))
        });
        root.insert(key("fields"), Yaml::Mapping(patterns.collect()));
    }
    if !cover.ground.maps.is_empty() {
        // as placement writes them
        let text = cover.ground.write();
        if let Ok(Yaml::Mapping(map)) = serde_yaml::from_str(&text)
            && let Some(maps) = map.get(key("maps"))
        {
            root.insert(key("maps"), maps.clone());
        }
    }
    root.insert(key("layers"), Yaml::Sequence(cover.layers.iter().map(layer).collect()));
    serde_yaml::to_string(&Yaml::Mapping(root)).unwrap_or_default()
}

fn fill(map: &mut Mapping, owner: Owner, settings: &BTreeMap<String, Setting>) {
    for field in fields_of(owner).filter(|x| x.name != "format") {
        let Some(setting) = settings.get(field.name) else { continue };
        let value = match (field.kind, setting) {
            (FieldKind::Likes, Setting::Spans(list)) => Yaml::Mapping(
                list.iter()
                    .map(|(name, [at, weight])| {
                        let mut like = Mapping::new();
                        like.insert(key("at"), number(*at));
                        like.insert(key("weight"), number(*weight));
                        (key(name), Yaml::Mapping(like))
                    })
                    .collect(),
            ),
            _ => yaml_of(setting, "along"),
        };
        map.insert(key(field.name), value);
    }
}

fn layer(x: &PartFile) -> Yaml {
    let mut map = Mapping::new();
    map.insert(key("id"), Yaml::String(x.id.clone()));
    if !x.name.is_empty() {
        map.insert(key("name"), Yaml::String(x.name.clone()));
    }
    if !x.on {
        map.insert(key("on"), Yaml::Bool(false));
    }
    map.insert(
        key("element"),
        Yaml::String(
            x.element()
                .unwrap_or(crate::ElementType::Strand)
                .name()
                .to_string(),
        ),
    );
    fill(&mut map, x.owner, &x.settings);
    Yaml::Mapping(map)
}
