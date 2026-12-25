//! A single element shown large, with handles for its shape.
use crate::centre::dot;
use crate::{CoverEditor, GrownView, scenery};
use covers_core::{CoverFile, CoverMesh, ElementType, Form, PartFile, Root, Setting, Sprig};
use curio_editor_api::egui::{Pos2, Ui, Vec2};
use curio_editor_api::{DrawnMesh, ViewResponse};

const SQUARE: bool = true;
const ROUND: bool = false;

// the element as its fields have it, before chance or a field of the ground changes it
fn usual(layer: &PartFile, index: usize) -> Sprig {
    let value = |name: &str| layer.value(name).value;
    let form = match layer.element().unwrap_or(ElementType::Strand) {
        ElementType::Strand => Form::Strand {
            height: value("height"),
            width: value("width"),
            bend: value("bend"),
            curl: value("curl"),
            facing: 0.7,
        },
        ElementType::Card => Form::Card { size: value("size"), upright: value("upright") },
        ElementType::Chip => Form::Chip {
            size: value("size"),
            long: value("long"),
            thick: value("thick"),
            tilt: value("tilt").to_radians(),
        },
        ElementType::Model => Form::Model {
            size: value("size"),
            tilt: value("tilt").to_radians(),
            which: 0,
        },
    };
    Sprig {
        ground: [0; 2],
        layer: index as u16,
        root: Root {
            place: [0.0; 3],
            up: [0.0, 1.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            ahead: [1.0, 0.0, 0.0],
        },
        form,
        hue: 12,
        shade: 2,
        rank: 0.0,
        phase: 0.5,
        stiffness: 0.5,
    }
}

// how far `moved` goes along the screen's way for one metre
fn along(moved: Vec2, way: Vec2) -> f32 {
    moved.dot(way) / way.length_sq().max(16.0)
}

impl CoverEditor {
    /// Where the camera first stands to see one element.
    pub(crate) fn close_look(&self, file: &CoverFile) -> ([f32; 3], [f32; 3]) {
        let size = self
            .close_up
            .and_then(|i| file.layers.get(i))
            .map_or(0.3, |x| usual(x, 0).form.size())
            .max(0.01);
        ([size * 0.5, size * 1.1, -size * 2.1], [size * 0.2, size * 0.42, 0.0])
    }

    pub(crate) fn close_meshes(&self, file: &CoverFile, view: &GrownView, index: usize) -> (Vec<DrawnMesh>, CoverMesh) {
        let sprig = usual(&file.layers[index], index);
        let mesh = view.cover.mesh(&[sprig], [0.0; 3], 0);
        let mut out = view.mesh(index, mesh.clone());
        out.push(scenery::plate(sprig.form.size().max(0.01) * 0.9, [0.16, 0.14, 0.12]));
        (out, mesh)
    }

    /// The handles of the element's shape. True when the file changed.
    pub(crate) fn close_handles(&mut self, ui: &mut Ui, layer: &mut PartFile, mesh: &CoverMesh, response: &ViewResponse) -> bool {
        let screen = |p: [f32; 3]| (response.to_screen)(p);
        let sprig = usual(layer, 0);
        let size = sprig.form.size().max(1e-3);
        // the middle of its highest corners
        let top = mesh.vertices.iter().map(|v| v.sway[0]).fold(0.0, f32::max);
        let tips: Vec<_> = mesh
            .vertices
            .iter()
            .filter(|v| v.sway[0] >= top - 1e-4)
            .collect();
        let tip = [0, 1, 2].map(|i| tips.iter().map(|v| v.position[i]).sum::<f32>() / tips.len().max(1) as f32);
        let mut changed = false;
        let mut set = |layer: &mut PartFile, name: &str, to: f32| {
            let Some(field) = layer.field(name) else { return };
            let mut value = layer.value(name);
            // whole steps an artist can tell apart
            value.value = ((to * 1000.0).round() / 1000.0).clamp(field.min, field.max);
            layer
                .settings
                .insert(name.to_string(), Setting::Value(value));
            changed = true;
        };
        // a handle at `at` that is dragged along the way to `to`, a metre further on in the scene
        let handle = |ui: &mut Ui, name: &str, at: [f32; 3], way: [f32; 3], square: bool, hint: &str| -> Option<f32> {
            let (from, to): (Pos2, Pos2) = (screen(at)?, screen([0, 1, 2].map(|i| at[i] + way[i] * size))?);
            dot(ui, name, from, square, hint).map(|moved| along(moved, to - from) * size)
        };
        let (up, ahead) = ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]);
        match sprig.form {
            Form::Strand { height, width, bend, .. } => {
                if let Some(by) = handle(ui, "height", [0.0, height, 0.0], up, SQUARE, "Height") {
                    set(layer, "height", height + by);
                }
                if let Some(by) = handle(ui, "bend", tip, ahead, ROUND, "Bend") {
                    set(layer, "bend", bend + by / size);
                }
                // clear of the foot, however thin it is
                let side = [0.7f32.sin(), 0.0, -0.7f32.cos()];
                let out = width * 0.5 + size * 0.06;
                if let Some(by) = handle(ui, "width", side.map(|x| x * out), side, SQUARE, "Width at its foot") {
                    set(layer, "width", width + by * 2.0);
                }
            }
            Form::Card { size, upright } => {
                if let Some(by) = handle(ui, "size", [0.0, 0.0, -size * 0.5], [0.0, 0.0, -1.0], SQUARE, "Size") {
                    set(layer, "size", size + by * 2.0);
                }
                if let Some(by) = handle(ui, "upright", tip, up, ROUND, "How far it stands up") {
                    set(layer, "upright", upright + by / size);
                }
            }
            Form::Chip { size, thick, .. } => {
                if let Some(by) = handle(ui, "size", [size * 0.5, 0.0, 0.0], ahead, SQUARE, "Size") {
                    set(layer, "size", size + by * 2.0);
                }
                if let Some(by) = handle(ui, "thick", [0.0, size * thick.max(0.02), 0.0], up, ROUND, "Thickness") {
                    set(layer, "thick", thick + by / size);
                }
            }
            Form::Model { size, .. } => {
                if let Some(by) = handle(ui, "size", [0.0, size, 0.0], up, SQUARE, "Size") {
                    set(layer, "size", size + by);
                }
            }
        }
        changed
    }
}
