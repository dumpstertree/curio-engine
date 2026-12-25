//! Handles dragged over the 3D view: the heap's outline and profile, and an opened piece's parts.
use curio_editor_api::egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use design_core::maths::{V3, add, mul};
use piles_core::{Built, HeapShape, PieceFile, PileFile, Setting, Surroundings, Value, turned};

const HEAP: Color32 = Color32::from_rgb(250, 235, 190);
const AXES: [Color32; 3] = [Color32::from_rgb(230, 110, 90), Color32::from_rgb(130, 210, 110), Color32::from_rgb(100, 160, 240)];

type ToScreen<'a> = &'a dyn Fn(V3) -> Option<Pos2>;

// a dot that can be dragged, and how far it was this frame
fn dot(ui: &mut Ui, id: impl std::hash::Hash, at: Pos2, colour: Color32, square: bool, hint: &str) -> Option<Vec2> {
    let response = ui.interact(Rect::from_center_size(at, Vec2::splat(15.0)), ui.id().with(("pile_handle", id)), Sense::drag());
    let size = if response.hovered() || response.dragged() { 6.5 } else { 4.5 };
    if square {
        ui.painter()
            .rect_filled(Rect::from_center_size(at, Vec2::splat(size * 2.0)), 1.0, colour);
    } else {
        ui.painter().circle_filled(at, size, colour);
    }
    let moved = response.dragged().then(|| response.drag_delta());
    response.on_hover_text(hint);
    moved.filter(|x| *x != Vec2::ZERO)
}

// how far along `way`, the screen's distance for one unit, `moved` goes
fn along(moved: Vec2, way: Vec2) -> f32 {
    // seen end on it could not be told how far
    moved.dot(way) / way.length_sq().max(16.0)
}

// `moved` in units of the two screen ways `a` and `b`
fn both(moved: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let area = a.x * b.y - a.y * b.x;
    if area.abs() < 40.0 {
        return (along(moved, a), 0.0);
    }
    ((moved.x * b.y - moved.y * b.x) / area, (a.x * moved.y - a.y * moved.x) / area)
}

/// The heap's size, profile and drawn outline. `scale` is what this seed's pile is made larger by. True when it changed.
pub fn heap(ui: &mut Ui, pile: &mut PileFile, around: &Surroundings, scale: f32, seed: u64, screen: ToScreen) -> bool {
    let shape = HeapShape::new(pile, scale, seed);
    let ground = |at: [f32; 2], up: f32| screen([at[0], around.ground_at(at[0], at[1]) + up, at[1]]);
    let mut changed = false;
    let mut set = |name: &str, value: f32, lo: f32, hi: f32| {
        // whole centimetres or hundredths, as the boxes show
        let value = ((value * 200.0).round() / 200.0).clamp(lo, hi);
        pile.settings
            .insert(name.to_string(), Setting::Number(value));
        changed = true;
    };
    let middle = ground([0.0; 2], 0.0);
    let half = shape.half;
    let (width, long) = (half[1] * 2.0 / scale, half[0] / half[1].max(1e-4));
    if let (Some(from), Some(at)) = (middle, ground([0.0, half[1]], 0.0))
        && let Some(moved) = dot(ui, "width", at, HEAP, true, "Width")
    {
        set("heap.width", width * (1.0 + along(moved, at - from)), 0.05, 50.0);
    }
    if let (Some(from), Some(at)) = (middle, ground([-half[0], 0.0], 0.0))
        && let Some(moved) = dot(ui, "long", at, HEAP, true, "Length")
    {
        set("heap.long", long * (1.0 + along(moved, at - from)), 1.0, 10.0);
    }
    let height = shape.height.max(0.01);
    let one_up = (height * 0.2).max(half[1] * 0.1);
    if let (Some(top), Some(over)) = (ground([0.0; 2], shape.height + half[1] * 0.12), ground([0.0; 2], shape.height + half[1] * 0.12 + one_up))
        && let Some(moved) = dot(ui, "height", top, HEAP, true, "Height")
    {
        set("heap.height", (shape.height + along(moved, over - top) * one_up) / scale, 0.0, 20.0);
    }
    if let Setting::Curve(mut curve) = pile.get("heap.profile") {
        let at = |out: f32, up: f32| ground(shape.place(out, if shape.is_banked() && half[0] > 0.0 { 0.5 } else { 0.0 }, 1.0), up * shape.height);
        let line: Vec<Pos2> = (0..=24)
            .filter_map(|k| at(k as f32 / 24.0, curve.at(k as f32 / 24.0)))
            .collect();
        ui.painter().line(line, Stroke::new(2.0_f32, HEAP));
        let count = curve.points.len();
        let mut moved_any = false;
        for i in 0..count {
            let [out, up] = curve.points[i];
            let (Some(p), Some(a), Some(b)) = (at(out, up), at(out + 0.1, up), at(out, up + 0.1)) else { continue };
            if let Some(moved) = dot(ui, ("profile", i), p, HEAP, false, "Profile: its height here") {
                let (x, y) = both(moved, a - p, b - p);
                let lo = if i > 0 { curve.points[i - 1][0] } else { 0.0 };
                let hi = curve.points.get(i + 1).map_or(1.0, |p| p[0]);
                curve.points[i] = [(out + x * 0.1).clamp(lo, hi), (up + y * 0.1).clamp(0.0, 1.0)];
                moved_any = true;
            }
        }
        if moved_any {
            pile.settings
                .insert("heap.profile".to_string(), Setting::Curve(curve));
            changed = true;
        }
    }
    if let Setting::Curve(mut curve) = pile.get("heap.outline") {
        let at = |round: f32, r: f32| {
            let (s, c) = (round * std::f32::consts::TAU).sin_cos();
            ground([c * r * half[0], s * r * half[1]], 0.0)
        };
        let mut moved_any = false;
        for i in 0..curve.points.len() {
            let [round, r] = curve.points[i];
            let (Some(p), Some(a), Some(b)) = (at(round, r), at(round + 0.02, r), at(round, r + 0.1)) else { continue };
            if let Some(moved) = dot(ui, ("outline", i), p, AXES[2], false, "Outline: how far out it is here") {
                let (x, y) = both(moved, a - p, b - p);
                let lo = if i > 0 { curve.points[i - 1][0] } else { 0.0 };
                let hi = curve.points.get(i + 1).map_or(1.0, |p| p[0]);
                curve.points[i] = [(round + x * 0.02).clamp(lo, hi), (r + y * 0.1).clamp(0.05, 2.0)];
                moved_any = true;
            }
        }
        if moved_any {
            pile.settings
                .insert("heap.outline".to_string(), Setting::Curve(curve));
            changed = true;
        }
    }
    changed
}

/// Arrows that move the part `part` of the opened piece `built` shows, rings that turn it, and a square that sizes it.
/// True when it changed.
pub fn part(ui: &mut Ui, part: &mut PieceFile, built: &Built, screen: ToScreen) -> bool {
    let Some(piece) = built.placed.first() else { return false };
    let place = |p: V3| (0..3).fold(piece.position, |at, i| add(at, mul(piece.axes[i], p[i])));
    let middle = part.vector("at");
    let Some(centre) = screen(place(middle)) else { return false };
    let mut changed = false;
    let reach = (part.value("size").value * 0.6).clamp(0.12, 0.6);
    let round = |x: f32, by: f32| (x * by).round() / by;
    for axis in 0..3 {
        let mut way = [0.0; 3];
        way[axis] = reach;
        let (Some(tip), Some(turn)) = (screen(place(add(middle, way))), screen(place(add(middle, mul(way, 1.45))))) else { continue };
        let painter = ui.painter().clone();
        painter.line_segment([centre, turn], Stroke::new(2.0_f32, AXES[axis]));
        let name = ["along", "up", "across"][axis];
        if let Some(moved) = dot(ui, ("move", axis), tip, AXES[axis], true, &format!("Move it {name}")) {
            let mut at = middle;
            at[axis] = round(at[axis] + along(moved, tip - centre) * reach, 1000.0).clamp(-4.0, 4.0);
            part.settings
                .insert("at".to_string(), Setting::Numbers(at.to_vec()));
            changed = true;
        }
        if let Some(moved) = dot(ui, ("turn", axis), turn, AXES[axis], false, &format!("Turn it round the line {name}: drag sideways to the line")) {
            let side = (turn - centre).normalized().rot90();
            let mut degrees = part.vector("turn");
            degrees[axis] = round((degrees[axis] + moved.dot(side) * 0.7 + 180.0).rem_euclid(360.0) - 180.0, 10.0);
            part.settings
                .insert("turn".to_string(), Setting::Numbers(degrees.to_vec()));
            changed = true;
        }
    }
    // its own length, which its turn shows
    let long = turned([part.value("size").value * 0.5, 0.0, 0.0], part.vector("turn"));
    if let (Some(a), Some(b)) = (screen(place(add(middle, long))), screen(place(add(middle, mul(long, -1.0))))) {
        ui.painter()
            .line_segment([a, b], Stroke::new(1.0_f32, Color32::from_white_alpha(110)));
        if let Some(moved) = dot(ui, "size", a, HEAP, true, "Size it") {
            let mut size: Value = part.value("size");
            size.value = round(size.value * (1.0 + along(moved, a - centre)), 1000.0).clamp(0.01, 4.0);
            part.settings
                .insert("size".to_string(), Setting::Value(size));
            changed = true;
        }
    }
    ui.painter()
        .text(centre + Vec2::new(8.0, 8.0), Align2::LEFT_TOP, part.title(), FontId::proportional(11.0), Color32::from_white_alpha(170));
    changed
}
