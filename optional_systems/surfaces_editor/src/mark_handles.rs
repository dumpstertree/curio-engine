//! Handles dragged over the 3D view that move, size and turn a mark where it is painted.
use curio_editor_api::egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use surfaces_core::{PartFile, Setting};

const HANDLE: Color32 = Color32::from_rgb(250, 235, 190);

type P3 = [f32; 3];

// a dot that can be dragged: how far it was this frame, and whether the pointer is on it
fn dot(ui: &mut Ui, id: &str, at: Pos2, square: bool, hint: &str) -> (Option<Vec2>, bool) {
    let response = ui.interact(Rect::from_center_size(at, Vec2::splat(16.0)), ui.id().with(("surface_handle", id)), Sense::click_and_drag());
    let over = response.hovered() || response.dragged();
    let size = if over { 6.5 } else { 4.5 };
    if square {
        ui.painter()
            .rect_filled(Rect::from_center_size(at, Vec2::splat(size * 2.0)), 1.0, HANDLE);
    } else {
        ui.painter().circle_filled(at, size, HANDLE);
    }
    let moved = response.dragged().then(|| response.drag_delta());
    response.on_hover_text(hint);
    (moved.filter(|x| *x != Vec2::ZERO), over)
}

// `moved` in units of the two screen ways `a` and `b`
fn both(moved: Vec2, a: Vec2, b: Vec2) -> Option<[f32; 2]> {
    let area = a.x * b.y - a.y * b.x;
    // seen edge on it could not be told how far
    (area.abs() > 25.0).then(|| [(moved.x * b.y - moved.y * b.x) / area, (a.x * moved.y - a.y * moved.x) / area])
}

/// `corners` are the mark's from the left top one round. Whether the file changed, and whether the pointer is on a handle.
pub fn show(ui: &mut Ui, layer: &mut PartFile, corners: [P3; 4], rect: Rect, screen: &dyn Fn(P3) -> Option<Pos2>) -> (bool, bool) {
    let mix = |a: P3, b: P3, t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    let middle = mix(corners[0], corners[2], 0.5);
    let width = layer.number("size").max(1e-3);
    let on = corners.map(screen);
    let [Some(a), Some(b), Some(c), Some(d)] = on else { return (false, false) };
    let Some(centre) = screen(middle).filter(|x| rect.contains(*x)) else { return (false, false) };
    let painter = ui.painter_at(rect);
    for (from, to) in [(a, b), (b, c), (c, d), (d, a)] {
        painter.line_segment([from, to], Stroke::new(3.0_f32, Color32::from_black_alpha(150)));
        painter.line_segment([from, to], Stroke::new(1.5_f32, HANDLE));
    }
    let round = |x: f32| (x * 100.0).round() / 100.0;
    let mut changed = false;
    let mut over = false;
    // its own ways across and down, and those before it was turned
    let unit = |to: P3| {
        let d = [0, 1, 2].map(|i| to[i] - corners[0][i]);
        let l = d.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        d.map(|x| x / l)
    };
    let (right, down) = (unit(corners[1]), unit(corners[3]));
    let (sin, cos) = layer.number("turn").to_radians().sin_cos();
    let across = [0, 1, 2].map(|i| right[i] * cos - down[i] * sin);
    let below = [0, 1, 2].map(|i| right[i] * sin + down[i] * cos);
    // a short way, so that neither goes behind the camera
    const STEP: f32 = 0.2;
    let way = |v: P3| screen([0, 1, 2].map(|i| middle[i] + v[i] * STEP)).map(|p| (p - centre) / STEP);
    if let (Some(x), Some(y)) = (way(across), way(below)) {
        let (moved, on) = dot(ui, "move", centre, true, "Move it");
        over |= on;
        if let Some([x, y]) = moved.and_then(|m| both(m, x, y)) {
            let [ox, oy] = layer.two("offset");
            let to = [round(ox + x), round(oy + y)].map(|x| x.clamp(-50.0, 50.0));
            layer
                .settings
                .insert("offset".to_string(), Setting::Numbers(to.to_vec()));
            changed = true;
        }
    }
    let (moved, on) = dot(ui, "size", c, true, "Size it");
    over |= on;
    if let Some(moved) = moved {
        let out = c - centre;
        let by = 1.0 + moved.dot(out) / out.length_sq().max(16.0);
        layer
            .settings
            .insert("size".to_string(), Setting::Number(round(width * by).clamp(0.02, 50.0)));
        changed = true;
    }
    let top = a.lerp(b, 0.5);
    let knob = top + (top - centre) * 0.35 + (top - centre).normalized() * 8.0;
    painter.line_segment([top, knob], Stroke::new(1.5_f32, HANDLE));
    let (moved, on) = dot(ui, "turn", knob, false, "Turn it");
    over |= on;
    if let Some(moved) = moved {
        let (from, to) = (knob - centre, knob + moved - centre);
        let by = (from.x * to.y - from.y * to.x)
            .atan2(from.dot(to))
            .to_degrees();
        let turn = (layer.number("turn") + by + 180.0).rem_euclid(360.0) - 180.0;
        layer
            .settings
            .insert("turn".to_string(), Setting::Number((turn * 10.0).round() / 10.0));
        changed = true;
    }
    (changed, over)
}
