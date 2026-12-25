//! Writing a `.space` file. Squares are written a row to a line, so a small space can be read and changed by eye.
use crate::Space;
use crate::format::yaml::{exact, key};
use serde_yaml::{Mapping, Value as Yaml};

pub fn write(space: &Space) -> String {
    let mut root = Mapping::new();
    root.insert(key("format"), Yaml::Number(1.into()));
    root.insert(key("width"), Yaml::Number(space.width.into()));
    root.insert(key("depth"), Yaml::Number(space.depth.into()));
    root.insert(key("square"), exact(space.square));
    if space.origin != [0.0; 2] {
        root.insert(key("origin"), numbers(&space.origin));
    }
    if space.open.iter().any(|x| !x) {
        root.insert(key("open"), marks(space, &space.open));
    }
    if let Some(height) = &space.height {
        root.insert(key("height"), rows(space, height));
    }
    if !space.tags.is_empty() {
        let tags = space
            .tags
            .iter()
            .map(|(name, x)| (key(name), marks(space, x)));
        root.insert(key("tags"), Yaml::Mapping(tags.collect()));
    }
    if !space.shapes.is_empty() {
        let shapes = space.shapes.iter().map(|shape| {
            let mut map = Mapping::new();
            let corners = |list: &[Vec<[f32; 2]>]| {
                Yaml::Sequence(
                    list.iter()
                        .map(|x| Yaml::Sequence(x.iter().map(|p| numbers(p)).collect()))
                        .collect(),
                )
            };
            if !shape.points.is_empty() {
                map.insert(key("points"), Yaml::Sequence(shape.points.iter().map(|x| numbers(x)).collect()));
            }
            if !shape.lines.is_empty() {
                map.insert(key("lines"), corners(&shape.lines));
            }
            if !shape.areas.is_empty() {
                map.insert(key("areas"), corners(&shape.areas));
            }
            (key(&shape.name), Yaml::Mapping(map))
        });
        root.insert(key("shapes"), Yaml::Mapping(shapes.collect()));
    }
    if !space.maps.is_empty() {
        let maps = space
            .maps
            .iter()
            .map(|(name, x)| (key(name), rows(space, x)));
        root.insert(key("maps"), Yaml::Mapping(maps.collect()));
    }
    serde_yaml::to_string(&Yaml::Mapping(root)).unwrap_or_default()
}

// on one line, as text: YAML would give every number a line of its own
fn numbers(list: &[f32]) -> Yaml {
    let text: Vec<String> = list.iter().map(|x| x.to_string()).collect();
    Yaml::String(text.join(" "))
}

fn marks(space: &Space, squares: &[bool]) -> Yaml {
    let row = |x: &[bool]| Yaml::String(x.iter().map(|x| if *x { '#' } else { '.' }).collect());
    Yaml::Sequence(squares.chunks(space.width.max(1)).map(row).collect())
}

fn rows(space: &Space, values: &[f32]) -> Yaml {
    Yaml::Sequence(values.chunks(space.width.max(1)).map(numbers).collect())
}
