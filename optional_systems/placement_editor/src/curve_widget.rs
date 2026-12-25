//! A map's curve edited as a graph, as in the plant designer: drag a point, double-click to add one, right-click to remove it.
use curio_editor_api::egui::{self, Color32, Pos2, Sense, Stroke, Ui, Vec2};
use placement_core::Curve;

type Shape = (&'static str, &'static [[f32; 2]]);

const SHAPES: [Shape; 6] = [
    ("As it is", &[]),
    ("Upside down", &[[0.0, 1.0], [1.0, 0.0]]),
    ("Late start", &[[0.0, 0.0], [0.5, 0.0], [1.0, 1.0]]),
    ("Early end", &[[0.0, 0.0], [0.5, 1.0], [1.0, 1.0]]),
    ("Hump", &[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]),
    ("Step", &[[0.0, 0.0], [0.5, 0.0], [0.5, 1.0], [1.0, 1.0]]),
];

/// True when it changed.
pub fn curve(ui: &mut Ui, curve: &mut Curve) -> bool {
    let mut changed = false;
    let id = ui.make_persistent_id("curve");
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("value in, value out").small().weak());
        egui::ComboBox::from_id_salt(id.with("shape"))
            .selected_text("Shape")
            .width(80.0)
            .show_ui(ui, |ui| {
                for (name, points) in SHAPES {
                    if ui.selectable_label(false, name).clicked() {
                        *curve = Curve { points: points.to_vec() };
                        changed = true;
                    }
                }
            });
    });
    let width = ui.available_width().clamp(120.0, 260.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    let to_screen = |p: [f32; 2]| Pos2::new(rect.left() + p[0] * rect.width(), rect.bottom() - p[1].clamp(0.0, 1.0) * rect.height());
    let from_screen = |p: Pos2| [((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0), ((rect.bottom() - p.y) / rect.height()).clamp(0.0, 1.0)];
    let line: Vec<Pos2> = if curve.points.is_empty() {
        vec![to_screen([0.0, 0.0]), to_screen([1.0, 1.0])]
    } else {
        let (first, last) = (curve.points[0], curve.points[curve.points.len() - 1]);
        [[0.0, first[1]]]
            .into_iter()
            .chain(curve.points.iter().copied())
            .chain([[1.0, last[1]]])
            .map(to_screen)
            .collect()
    };
    painter.add(egui::Shape::line(line, Stroke::new(1.5_f32, Color32::from_rgb(230, 200, 120))));
    if curve.points.is_empty() && (response.drag_started() || response.double_clicked()) {
        curve.points = vec![[0.0, 0.0], [1.0, 1.0]];
    }
    let dragging = id.with("dragging");
    let mut held: Option<usize> = ui.data(|d| d.get_temp(dragging));
    if let Some(pointer) = response.interact_pointer_pos() {
        let nearest = curve
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| (i, to_screen(*p).distance(pointer)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|x| x.1 < 10.0)
            .map(|x| x.0);
        if response.drag_started() {
            held = nearest;
        }
        if response.double_clicked() && nearest.is_none() {
            curve.points.push(from_screen(pointer));
            curve.tidy();
            changed = true;
        }
        if response.secondary_clicked() {
            if let Some(i) = nearest.filter(|_| curve.points.len() > 2) {
                curve.points.remove(i);
                changed = true;
            }
        }
        if let (Some(i), true) = (held, response.dragged()) {
            // kept between its neighbours, so the points stay in order while one is dragged
            let low = if i > 0 { curve.points[i - 1][0] } else { 0.0 };
            let high = curve.points.get(i + 1).map_or(1.0, |p| p[0]);
            if let Some(p) = curve.points.get_mut(i) {
                let [x, y] = from_screen(pointer);
                *p = [x.clamp(low, high), y];
                changed = true;
            }
        }
    }
    if response.drag_stopped() {
        held = None;
    }
    ui.data_mut(|d| d.insert_temp(dragging, held));
    for p in &curve.points {
        painter.circle_filled(to_screen(*p), 3.5, Color32::from_rgb(240, 230, 200));
    }
    response.on_hover_text("Drag a point; double-click to add one; right-click one to remove it");
    changed
}
