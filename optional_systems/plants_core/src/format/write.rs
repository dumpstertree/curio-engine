//! Writing a `.plant` file: the plant's fields in the order of `FIELDS`, then its layers, levels and states.
use crate::{FIELDS, LayerFile, Level, PlantFile, fields_of};
use design_core::writing::{key, number, setting as yaml_of};
use serde_yaml::{Mapping, Value as Yaml};

pub fn write(plant: &PlantFile) -> String {
    let mut root = Mapping::new();
    root.insert(key("format"), Yaml::Number(1.into()));
    let mut groups: Vec<(&str, Mapping)> = vec![];
    for field in fields_of(None).filter(|x| x.name != "format") {
        let Some(setting) = plant.settings.get(field.name) else { continue };
        match field.name.split_once('.') {
            Some((group, name)) => {
                let index = match groups.iter().position(|(x, _)| *x == group) {
                    Some(i) => i,
                    None => {
                        groups.push((group, Mapping::new()));
                        groups.len() - 1
                    }
                };
                groups[index].1.insert(key(name), yaml_of(setting, "along"));
            }
            None => {
                root.insert(key(field.name), yaml_of(setting, "along"));
            }
        }
    }
    for (group, map) in groups {
        root.insert(key(group), Yaml::Mapping(map));
    }
    if plant.levels != Level::defaults() {
        let levels = plant.levels.iter().map(|x| {
            let mut map = Mapping::new();
            map.insert(key("from"), number(x.from));
            map.insert(key("leaves"), number(x.leaves));
            map.insert(key("skip_under"), number(x.skip_under));
            map.insert(key("sides"), number(x.sides));
            map.insert(key("casts_shadows"), Yaml::Bool(x.casts_shadows));
            Yaml::Mapping(map)
        });
        root.insert(key("levels"), Yaml::Sequence(levels.collect()));
    }
    if !plant.states.is_empty() {
        let mut states = Mapping::new();
        for state in &plant.states {
            let mut map = Mapping::new();
            for field in crate::PlantState::FIELDS {
                if let Some(x) = state.get(field) {
                    map.insert(key(field), number(x));
                }
            }
            states.insert(key(&state.name), Yaml::Mapping(map));
        }
        root.insert(key("states"), Yaml::Mapping(states));
    }
    root.insert(key("layers"), Yaml::Sequence(plant.layers.iter().map(layer).collect()));
    serde_yaml::to_string(&Yaml::Mapping(root)).unwrap_or_default()
}

fn layer(layer: &LayerFile) -> Yaml {
    let mut map = Mapping::new();
    map.insert(key("id"), Yaml::String(layer.id.clone()));
    map.insert(key("type"), Yaml::String(layer.kind.name().to_string()));
    if !layer.name.is_empty() {
        map.insert(key("name"), Yaml::String(layer.name.clone()));
    }
    if !layer.on {
        map.insert(key("on"), Yaml::Bool(false));
    }
    for field in FIELDS.iter().filter(|x| x.takes(Some(layer.kind))) {
        if let Some(setting) = layer.settings.get(field.name) {
            map.insert(key(field.name), yaml_of(setting, "along"));
        }
    }
    if !layer.layers.is_empty() {
        map.insert(key("layers"), Yaml::Sequence(layer.layers.iter().map(self::layer).collect()));
    }
    Yaml::Mapping(map)
}
