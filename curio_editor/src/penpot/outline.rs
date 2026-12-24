//! Vector outlines of Penpot paths, ellipses and boolean groups, as `UiPath`s in the shape's own
//! upright box (0..width, 0..height), ready for a ui_overlay `vector` leaf.

use crate::penpot::parse::{field, items, num_of, read_box, str_of};

use curio_core::Vector2;
use serde_json::Value;
use ui_overlay::{UiPath, UiPathCommand, UiVectorMesh};

// how far a flattened curve may stray when a boolean has to be rebuilt from its children
const BOOL_TOLERANCE: f32 = 0.05;

/// The outline of `shape` in its upright box and whether it fills even-odd; None when the shape
/// is not a path, ellipse or boolean, or its geometry cannot be read.
pub fn local_outline(objects: &Value, shape: &Value) -> Option<(UiPath, bool)> {
    let (x, y, width, height) = read_box(shape);
    if str_of(shape, "type").as_deref() == Some("circle") {
        return Some((UiPath::ellipse(0.0, 0.0, width as f32, height as f32), false));
    }
    let (page, even_odd) = page_outline(objects, shape, 0)?;
    let to_box = page_to_box(shape);
    let local = page.map(|p| {
        let upright = to_box(p);
        Vector2::new(upright.x - x as f32, upright.y - y as f32)
    });
    Some((local, even_odd))
}

/// Outline in page coordinates: a path's or boolean's `content` as stored, a primitive's box
/// turned onto the page, or a boolean or group rebuilt from its visible children.
fn page_outline(objects: &Value, shape: &Value, depth: usize) -> Option<(UiPath, bool)> {
    let kind = str_of(shape, "type").unwrap_or_default();
    let content = field(shape, "content")
        .and_then(read_content)
        .or_else(|| field(shape, "bool-content").and_then(read_content));
    match kind.as_str() {
        "path" => content.map(|path| (path, even_odd_of(shape))),
        "bool" if content.is_some() => content.map(|path| (path, even_odd_of(shape))),
        "bool" | "group" if depth < 64 => {
            let mut parts = Vec::new();
            for child in items(shape, "shapes") {
                let Some(child) = child.as_str().and_then(|id| objects.get(id)) else { continue };
                if matches!(field(child, "hidden"), Some(Value::Bool(true))) {
                    continue;
                }
                if let Some((path, even_odd)) = page_outline(objects, child, depth + 1) {
                    parts.push((path.flatten(BOOL_TOLERANCE), even_odd));
                }
            }
            if parts.is_empty() {
                return None;
            }
            let shapes: Vec<(&[Vec<Vector2>], bool)> = parts
                .iter()
                .map(|(polygons, rule)| (polygons.as_slice(), *rule))
                .collect();
            // the bottom child is the one the others are cut from (a guess: Penpot stores the result)
            let mesh = match str_of(shape, "bool-type")
                .as_deref()
                .filter(|_| kind == "bool")
            {
                Some("difference") => UiVectorMesh::combine(&shapes, |inside| inside[0] && !inside[1..].iter().any(|i| *i)),
                Some("intersection") => UiVectorMesh::combine(&shapes, |inside| inside.iter().all(|i| *i)),
                Some("exclude") => UiVectorMesh::combine(&shapes, |inside| inside.iter().filter(|i| **i).count() % 2 == 1),
                _ => UiVectorMesh::combine(&shapes, |inside| inside.iter().any(|i| *i)),
            };
            Some((polygons_path(&mesh.outlines()), true))
        }
        "circle" | "rect" | "frame" | "image" => {
            let (x, y, width, height) = read_box(shape);
            let (x, y, width, height) = (x as f32, y as f32, width as f32, height as f32);
            let upright = if kind == "circle" {
                UiPath::ellipse(x, y, width, height)
            } else {
                polygons_path(&[vec![Vector2::new(x, y), Vector2::new(x + width, y), Vector2::new(x + width, y + height), Vector2::new(x, y + height)]])
            };
            Some((upright.map(box_to_page(shape)), false))
        }
        _ => None,
    }
}

/// Penpot path content: a list of `{command, params}` segments, or SVG path data.
fn read_content(content: &Value) -> Option<UiPath> {
    let path = match content {
        Value::String(data) => UiPath::parse(data),
        Value::Array(segments) => {
            let mut commands = Vec::new();
            for segment in segments {
                let params = field(segment, "params").unwrap_or(&Value::Null);
                let point = |kx: &str, ky: &str| Some(Vector2::new(num_of(params, kx)? as f32, num_of(params, ky)? as f32));
                let command = match str_of(segment, "command").as_deref() {
                    Some("move-to") => point("x", "y").map(UiPathCommand::MoveTo),
                    Some("line-to") => point("x", "y").map(UiPathCommand::LineTo),
                    Some("curve-to") => match (point("c1x", "c1y"), point("c2x", "c2y"), point("x", "y")) {
                        (Some(c1), Some(c2), Some(end)) => Some(UiPathCommand::CubicTo(c1, c2, end)),
                        _ => None,
                    },
                    Some("close-path") => Some(UiPathCommand::Close),
                    _ => None,
                };
                commands.push(command?);
            }
            UiPath { commands }
        }
        _ => return None,
    };
    if path.commands.is_empty() {
        None
    } else {
        Some(path)
    }
}

// SVG-imported shapes keep their `fill-rule` in `svg-attrs`; Penpot's own paths fill nonzero
fn even_odd_of(shape: &Value) -> bool {
    let rule = field(shape, "svg-attrs")
        .and_then(|attrs| str_of(attrs, "fill-rule"))
        .or_else(|| str_of(shape, "fill-rule"));
    rule.as_deref() == Some("evenodd")
}

fn polygons_path(polygons: &[Vec<Vector2>]) -> UiPath {
    let mut commands = Vec::new();
    for polygon in polygons {
        for (i, p) in polygon.iter().enumerate() {
            commands.push(if i == 0 { UiPathCommand::MoveTo(*p) } else { UiPathCommand::LineTo(*p) });
        }
        commands.push(UiPathCommand::Close);
    }
    UiPath { commands }
}

/// Penpot turns a shape's upright box about its centre: `transform` (box -> page) when stored,
/// else its clockwise `rotation`.
fn box_to_page(shape: &Value) -> impl Fn(Vector2) -> Vector2 {
    let matrix = read_matrix(shape, "transform").unwrap_or_else(|| {
        let (sin, cos) = num_of(shape, "rotation")
            .unwrap_or(0.0)
            .to_radians()
            .sin_cos();
        [cos, sin, -sin, cos, 0.0, 0.0]
    });
    about_centre(shape, matrix)
}

fn page_to_box(shape: &Value) -> impl Fn(Vector2) -> Vector2 {
    let matrix = read_matrix(shape, "transform-inverse").unwrap_or_else(|| {
        let (sin, cos) = num_of(shape, "rotation")
            .unwrap_or(0.0)
            .to_radians()
            .sin_cos();
        [cos, -sin, sin, cos, 0.0, 0.0]
    });
    about_centre(shape, matrix)
}

// `[a, b, c, d, e, f]` applied about the box centre: x' = a x + c y + e, y' = b x + d y + f
fn about_centre(shape: &Value, [a, b, c, d, e, f]: [f64; 6]) -> impl Fn(Vector2) -> Vector2 {
    let (x, y, width, height) = read_box(shape);
    let (cx, cy) = (x + width * 0.5, y + height * 0.5);
    move |p: Vector2| {
        let (dx, dy) = (p.x as f64 - cx, p.y as f64 - cy);
        Vector2::new((cx + a * dx + c * dy + e) as f32, (cy + b * dx + d * dy + f) as f32)
    }
}

fn read_matrix(shape: &Value, key: &str) -> Option<[f64; 6]> {
    let m = field(shape, key)?;
    Some([num_of(m, "a")?, num_of(m, "b")?, num_of(m, "c")?, num_of(m, "d")?, num_of(m, "e").unwrap_or(0.0), num_of(m, "f").unwrap_or(0.0)])
}
