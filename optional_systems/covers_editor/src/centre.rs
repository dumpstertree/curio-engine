//! The 3D view.
use crate::ground_look::GroundLook;
use crate::{CoverAction, CoverEditor, GrownView, Selection, ViewMode, colours, lists_panel, scenery};
use covers_core::{CoverFile, ElementType, STARTING_POINTS, Setting, TILE};
use curio_editor_api::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use curio_editor_api::{Asset, Drawing, DrawnMesh, ViewOptions, ViewResponse};

const HANDLE: Color32 = Color32::from_rgb(250, 235, 190);
// more elements than this at once and only the nearest tiles are shown: each takes a few hundred bytes
const MOST: f32 = 1_000_000.0;
// metres round the eye that are shown in full while a slider is dragged
const QUICK: f32 = 12.0;

pub type Tiles = Vec<([i32; 2], usize)>;

/// A dot that can be dragged, and how far it was this frame.
pub fn dot(ui: &mut Ui, id: impl std::hash::Hash, at: Pos2, square: bool, hint: &str) -> Option<Vec2> {
    let response = ui.interact(Rect::from_center_size(at, Vec2::splat(16.0)), ui.id().with(("cover_handle", id)), Sense::drag());
    let size = if response.hovered() || response.dragged() { 6.5 } else { 4.5 };
    if square {
        ui.painter()
            .rect_filled(Rect::from_center_size(at, Vec2::splat(size * 2.0)), 1.0, HANDLE);
    } else {
        ui.painter().circle_filled(at, size, HANDLE);
    }
    let moved = response.dragged().then(|| response.drag_delta());
    response.on_hover_text(hint);
    moved.filter(|x| *x != Vec2::ZERO)
}

impl CoverEditor {
    /// The tiles the view shows from where the camera was last, each at its step; fewer when `quick`. Then
    /// whether some had to be left out.
    pub(crate) fn tiles(&self, file: &CoverFile, view: &GrownView, quick: bool) -> (Tiles, bool) {
        let eye = self.camera.0;
        let mut tiles = view.cover.in_reach(eye);
        let far = |x: &([i32; 2], usize)| view.cover.distance(x.0, eye);
        if quick {
            tiles.retain(|x| far(x) < QUICK);
        }
        tiles.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let to_a_tile = file
            .layers
            .iter()
            .filter(|x| x.on)
            .map(|x| x.number("density"))
            .sum::<f32>()
            * (TILE * TILE) as f32;
        let all = tiles.len();
        let mut sum = 0.0;
        let mut kept = 0;
        for (_, step) in &tiles {
            // about as many are gone as it is far on the way from near to far
            sum += to_a_tile * (1.0 - view.cover.near_far.steps[*step].away);
            if kept >= 4 && sum > MOST {
                break;
            }
            kept += 1;
        }
        tiles.truncate(kept);
        (tiles, kept < all)
    }

    /// True when the file changed.
    pub(crate) fn centre(&mut self, ui: &mut Ui, asset: &mut Asset, file: &mut CoverFile, view: &GrownView, tiles: Tiles) -> bool {
        let size = ui.available_size().max(Vec2::splat(80.0));
        if let Some(index) = self.close_up {
            return self.one(ui, asset, file, view, index, size);
        }
        let area = Rect::from_min_size(ui.cursor().min, size);
        let changed = match self.split {
            Some(metres) => {
                let half = Vec2::new((size.x - 6.0) * 0.5, size.y);
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (near, _) = self.tiles(file, view, true);
                    let step = view.cover.near_far.at(metres);
                    let far: Tiles = step
                        .map(|step| near.iter().map(|x| (x.0, step)).collect())
                        .unwrap_or_default();
                    let near: Tiles = near.into_iter().map(|x| (x.0, 0)).collect();
                    // the right one stands where the left one does
                    let place = self.place.take();
                    let left = self.field(ui, asset, file, view, near, half, "", place);
                    changed |= left.1;
                    let place = Some(self.camera);
                    let right = self.field(ui, asset, file, view, far, half, "#far", place);
                    for (rect, text) in [(left.0, "every element".to_string()), (right.0, format!("as it is {metres:.0} m away"))] {
                        ui.painter()
                            .text(rect.left_top() + Vec2::new(8.0, 8.0), Align2::LEFT_TOP, text, FontId::proportional(12.0), HANDLE);
                    }
                });
                changed
            }
            None => {
                let place = self.place.take();
                self.field(ui, asset, file, view, tiles, size, "", place).1
            }
        };
        if file.layers.is_empty() { self.empty(ui, area, file) || changed } else { changed }
    }

    // the wind of this frame, as every view of it has it
    fn wind_now(&mut self, ui: &Ui) -> [[f32; 4]; 2] {
        self.blown.advance(ui.input(|i| i.time), &self.wind);
        self.blown.uniform(&self.wind)
    }

    // one view of the ground, and whether the file changed. A name of its own in `key` gives it a camera of its own
    #[allow(clippy::too_many_arguments)]
    fn field(&mut self, ui: &mut Ui, asset: &mut Asset, file: &mut CoverFile, view: &GrownView, tiles: Tiles, size: Vec2, key: &str, place: Option<([f32; 3], [f32; 3])>) -> (Rect, bool) {
        let look = self.ground_look();
        let shown = match look {
            GroundLook::Field(_) => self.over_field,
            GroundLook::Thickness => false,
            GroundLook::Stained => self.mode != ViewMode::Ground,
        };
        let mut meshes: Vec<DrawnMesh> = view.ground(look).into_iter().collect();
        if shown {
            let steps = view.cover.near_far.steps.len();
            let (mode, chosen) = (self.mode, self.selection.layer());
            let mut own = view.meshes(&tiles, self.alone, |layer, step| match mode {
                ViewMode::Layers => Some(colours::nth(layer)),
                ViewMode::Distance => {
                    // near, middle and far, darker by the step
                    let which = if step == 0 { 2 } else { (step * 2 / steps).min(1) };
                    Some(colours::nth(which).map(|x| x * (1.0 - 0.5 * (step % 2) as f32 * 0.4)))
                }
                _ => None,
            });
            // the chosen layer stands out a little
            for mesh in own
                .iter_mut()
                .filter(|x| chosen == Some(x.object) && file.layers.len() > 1)
            {
                (0..3).for_each(|i| mesh.tint[i] *= 1.25);
            }
            meshes.extend(own);
        }
        if self.figure {
            let t = self.camera.1;
            meshes.push(scenery::figure([t[0], view.cover.ground_at([t[0], t[2]]), t[2]]));
        }
        let Some(viewer) = asset.view.as_deref_mut() else { return (Rect::NOTHING, false) };
        let mut options = ViewOptions::new(&format!("{}{key}", asset.path.display()));
        options.look = place;
        options.lines = self.game_look.then_some(self.lines);
        options.light = Some((self.sun, self.light_colour));
        options.wind = self.wind_now(ui);
        let response = viewer.show(ui, size, &Drawing { meshes, moving: self.wind.strength > 0.0 }, &options);
        if key.is_empty() {
            if self.camera != response.camera {
                // what is near and far follows a frame behind
                ui.ctx().request_repaint();
            }
            self.camera = response.camera;
        }
        if let Some(layer) = response.picked.filter(|x| *x < file.layers.len()) {
            self.selection = Selection::Layer(layer);
        }
        let mut changed = false;
        if let (Selection::Field(i), true) = (self.selection, key.is_empty()) {
            changed = self.field_handles(ui, file, view, i, &response);
        }
        (response.response.rect, changed)
    }

    // the size of a field as a line that can be dragged, and which way it points
    fn field_handles(&mut self, ui: &mut Ui, file: &mut CoverFile, view: &GrownView, index: usize, response: &ViewResponse) -> bool {
        let Some(pattern) = file.patterns.get_mut(index) else { return false };
        let (eye, target) = self.camera;
        let rect = response.response.rect;
        let painter = ui.painter_at(rect);
        let on = |x: f32, z: f32| (response.to_screen)([x, view.cover.ground_at([x, z]) + 0.03, z]).filter(|p| rect.contains(*p));
        if pattern.number("turn") > 0.0 {
            for i in 0..121 {
                let at = [target[0] + (i % 11 - 5) as f32 * 1.5, target[2] + (i / 11 - 5) as f32 * 1.5];
                let Some(way) = view
                    .cover
                    .pattern_at(index, at[0], at[1])
                    .and_then(|x| x.way)
                else {
                    continue;
                };
                let (s, c) = way.sin_cos();
                if let (Some(a), Some(b)) = (on(at[0], at[1]), on(at[0] + s, at[1] + c)) {
                    painter.arrow(a, b - a, Stroke::new(1.5_f32, Color32::from_white_alpha(170)));
                }
            }
        }
        // across the view, so it is never seen end on
        let away = [target[0] - eye[0], target[2] - eye[2]];
        let l = away[0].hypot(away[1]).max(1e-3);
        let right = [-away[1] / l, away[0] / l];
        let size = pattern.number("size");
        // past the side of the view a shorter line stands for it
        let length = size.min(l * 0.8);
        let (Some(from), Some(to)) = (on(target[0], target[2]), on(target[0] + right[0] * length, target[2] + right[1] * length)) else { return false };
        // dark behind, as a heat map can be as pale as the line
        let dark = Color32::from_black_alpha(190);
        painter.line_segment([from, to], Stroke::new(5.0_f32, dark));
        painter.circle_filled(to, 8.0, dark);
        painter.line_segment([from, to], Stroke::new(2.0_f32, HANDLE));
        painter.circle_filled(from, 3.5, HANDLE);
        let label = painter.layout_no_wrap(format!("{size:.2} m"), FontId::proportional(12.0), HANDLE);
        let at = from.lerp(to, 0.5) - Vec2::new(label.size().x * 0.5, label.size().y + 9.0);
        painter.rect_filled(Rect::from_min_size(at, label.size()).expand(3.0), 2.0, dark);
        painter.galley(at, label, HANDLE);
        let Some(moved) = dot(ui, "field size", to, false, "How far apart its highs and lows are") else { return false };
        let by = 1.0 + moved.dot(to - from) / (to - from).length_sq().max(16.0);
        let size = ((size * by.clamp(0.2, 5.0)) * 100.0).round() / 100.0;
        pattern
            .settings
            .insert("size".to_string(), Setting::Number(size.clamp(0.05, 1000.0)));
        true
    }

    // a single element of a layer
    fn one(&mut self, ui: &mut Ui, asset: &mut Asset, file: &mut CoverFile, view: &GrownView, index: usize, size: Vec2) -> bool {
        let (meshes, mesh) = self.close_meshes(file, view, index);
        let Some(viewer) = asset.view.as_deref_mut() else { return false };
        let mut options = ViewOptions::new(&format!("{}#one{index}", asset.path.display()));
        options.look = self.place.take();
        options.light = Some((self.sun, self.light_colour));
        options.wind = self.wind_now(ui);
        let response = viewer.show(ui, size, &Drawing { meshes, moving: self.wind.strength > 0.0 }, &options);
        let Some(layer) = file.layers.get_mut(index) else { return false };
        self.close_handles(ui, layer, &mesh, &response)
    }

    fn empty(&mut self, ui: &mut Ui, rect: Rect, file: &mut CoverFile) -> bool {
        let mut changed = false;
        let area = Rect::from_center_size(rect.center(), Vec2::new(320.0, 240.0));
        ui.painter().rect_filled(area, 6.0, ui.visuals().panel_fill);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area.shrink(12.0)), |ui| {
            ui.vertical_centered(|ui| {
                ui.label("No layers yet. Add one, or start from an example.");
                ui.add_space(6.0);
                if ui.button("+ Add strands").clicked() {
                    changed |= lists_panel::apply(self, file, CoverAction::AddLayer(ElementType::Strand));
                }
                ui.add_space(4.0);
                for pair in STARTING_POINTS.chunks(2) {
                    ui.columns(2, |columns| {
                        for (ui, (name, text)) in columns.iter_mut().zip(pair) {
                            if ui.button(*name).clicked() {
                                *file = CoverFile::read(text).0;
                                changed = true;
                            }
                        }
                    });
                }
            });
        });
        changed
    }
}
