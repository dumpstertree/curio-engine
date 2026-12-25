//! The 3D view: what is seen, what a click chooses, and pictures dropped on it.
use crate::laid_view::LaidView;
use crate::pick::pick;
use crate::{Selection, StandOn, SurfaceAction, SurfaceEditor, ViewMode, lists_panel, mark_handles, scenery};
use curio_editor_api::egui::{self, Align2, Color32, FontId, Pos2, Rect, Ui, Vec2};
use curio_editor_api::{Asset, Drawing, DrawnMesh, ViewOptions, ViewResponse};
use std::sync::Arc;
use surfaces_core::{LayerType, Look, PartFile, Place, STARTING_POINTS, Setting, SurfaceAt, SurfaceFile};

// how much of a layer there has to be for a click to choose it
const PLAIN: f32 = 0.35;

impl SurfaceEditor {
    /// Where the camera first stands, and what it looks at.
    pub(crate) fn first_look(&self, place: &Place, on: &StandOn) -> ([f32; 3], [f32; 3]) {
        if self.wide {
            return ([24.0, 42.0, 40.0], [24.0, 0.0, 24.0]);
        }
        let ahead = |face: &surfaces_core::Face| {
            let far = (face.width.max(face.height) * 1.1).min(7.0);
            let middle = face.width * 0.5;
            (face.place(middle + far * 0.25, 1.65, far), face.place(middle, face.height * 0.45, 0.0))
        };
        match on {
            StandOn::Column => {
                if let Some(x) = place.columns.first() {
                    let [a, b, c] = x.foot;
                    return ([a - 1.4, b + 1.65, c + 2.6], [a, b + 1.2, c]);
                }
            }
            StandOn::Wall | StandOn::Mesh(_) => {
                if let Some(i) = crate::laid_view::longest(place) {
                    return ahead(&place.faces[i]);
                }
            }
            StandOn::Room | StandOn::Floor => {}
        }
        let Some(space) = &place.space else { return self.camera };
        // a sample's corner is at its origin; in a space of the project the open ground nearest its middle is stood on
        if crate::TRY_PLACES.contains(&self.place_name.as_str()) {
            return ([4.0, 1.65, 6.6], [1.6, 0.85, 1.2]);
        }
        let middle = [0, 1].map(|i| space.origin[i] + space.size()[i] * 0.5);
        let far = |i: &usize| {
            let p = space.centre(*i);
            (p[0] - middle[0]).hypot(p[1] - middle[1])
        };
        let stand = (0..space.squares())
            .filter(|i| space.is_open(*i))
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .map_or(middle, |i| space.centre(i));
        let y = space.height_at(stand);
        ([stand[0], y + 1.65, stand[1]], [stand[0] - 2.0, y + 0.6, stand[1] - 3.0])
    }

    /// What the view shows it as, by what is chosen.
    pub(crate) fn look(&self, now: f64) -> Look {
        if let Some((follows, _)) = self.follows.filter(|x| now - x.1 < 0.2) {
            return Look::Follows(follows);
        }
        if !self.map.is_empty() {
            return Look::Map;
        }
        match (self.mode, self.piece) {
            (ViewMode::Lit | ViewMode::Plain, Some(piece)) if self.selection == Selection::Pattern => Look::Piece(piece),
            (mode, _) => mode.look(),
        }
    }

    /// True when the file changed.
    pub(crate) fn centre(&mut self, ui: &mut Ui, asset: &mut Asset, file: &mut SurfaceFile, view: &LaidView, now: f64) -> bool {
        let size = ui.available_size().max(Vec2::splat(80.0));
        let area = Rect::from_min_size(ui.cursor().min, size);
        let look = self.look(now);
        let sheets = view.sheets(look);
        let place = view.surface.place();
        let lit = self.mode == ViewMode::Lit && matches!(look, Look::Real | Look::Piece(_));
        let mut meshes: Vec<DrawnMesh> = sheets
            .iter()
            .map(|x| scenery::drawn(0, x.mesh.clone(), [0.0; 3], [1.0; 3], Some(x.picture.clone()), lit))
            .collect();
        if let (StandOn::Mesh(_), Some(face)) = (&self.on, place.faces.first())
            && let Some(skin) = &face.skin
        {
            let own = file.base.colours("colours")[0].rgb.map(|x| x.powf(2.2));
            meshes.push(scenery::drawn(scenery::SCENERY, Arc::new(scenery::wall(face, skin)), [0.0; 3], own, None, lit));
        }
        if self.figure {
            let t = self.camera.1;
            meshes.push(scenery::figure([
                t[0] + 0.6,
                place
                    .space
                    .as_ref()
                    .map_or(0.0, |x| x.height_at([t[0], t[2]])),
                t[2] + 0.6,
            ]));
        }
        let mut options = ViewOptions::new(&asset.path.display().to_string());
        if std::mem::take(&mut self.frame_next) {
            options.look = Some(self.first_look(place, &self.on));
        }
        options.lines = self.game_look.then_some(self.lines);
        options.light = Some((self.sun, self.light_colour));
        let Some(viewer) = asset.view.as_deref_mut() else { return false };
        let response = viewer.show(ui, size, &Drawing { meshes, moving: false }, &options);
        self.camera = response.camera;
        let rect = response.response.rect;
        let find = |at: Pos2| pick(&sheets, response.camera.0, at, &response.to_screen);

        let mut changed = false;
        if let Some(path) = response.response.dnd_release_payload::<String>()
            && let Some(at) = ui.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos()))
        {
            changed |= self.drop_picture(file, view, &path, asset.project, find(at));
        }
        let mut held = false;
        if let Some(i) = self.selection.layer()
            && let Some(layer) = file
                .layers
                .get_mut(i)
                .filter(|x| x.kind() == Some(LayerType::Mark))
        {
            let corners = view
                .surface
                .marks()
                .into_iter()
                .filter(|x| x.0 == layer.id)
                .map(|x| x.1);
            let eye = response.camera.0;
            let far = |c: &[[f32; 3]; 4]| {
                (0..3)
                    .map(|k| ((c[0][k] + c[2][k]) * 0.5 - eye[k]).powi(2))
                    .sum::<f32>()
            };
            if let Some(corners) = corners.min_by(|a, b| far(a).total_cmp(&far(b))) {
                let (moved, touched) = mark_handles::show(ui, layer, corners, rect, &response.to_screen);
                changed |= moved;
                held = touched;
            }
        }
        if response.response.clicked()
            && !held
            && let Some(at) = response.response.interact_pointer_pos()
        {
            self.click(file, view, find(at));
        }
        self.hint(ui, &response, view, &find);
        if file.layers.is_empty() && file.pattern.text("kind") == "none" { self.empty(ui, area, file) || changed } else { changed }
    }

    // what is there at a place that was found
    fn ask(&self, view: &LaidView, at: [f32; 3]) -> SurfaceAt {
        if let (StandOn::Mesh(_), Some(face)) = (&self.on, view.surface.place().faces.first()) {
            return view
                .surface
                .face_at(0, at[0] - face.foot[0], at[1] - face.foot[1])
                .unwrap_or_else(|| view.surface.at(at));
        }
        view.surface.at(at)
    }

    /// Chooses the topmost layer that shows there, or the piece under it.
    fn click(&mut self, file: &SurfaceFile, view: &LaidView, at: Option<[f32; 3]>) {
        let Some(at) = at else { return };
        let here = self.ask(view, at);
        self.piece = None;
        let top = here
            .layers
            .iter()
            .rev()
            .find(|x| x.amount > PLAIN)
            .and_then(|x| file.layers.iter().position(|y| y.id == x.id));
        self.selection = match top {
            Some(i) => Selection::Layer(i),
            None if here.piece.is_some() => Selection::Pattern,
            None => Selection::Base,
        };
        if top.is_none() {
            self.piece = here.piece.map(|x| x.key);
        }
    }

    // the name of what is under the pointer
    fn hint(&self, ui: &Ui, response: &ViewResponse, view: &LaidView, find: &dyn Fn(Pos2) -> Option<[f32; 3]>) {
        let Some(at) = response
            .response
            .hover_pos()
            .filter(|_| !ui.input(|i| i.pointer.any_down()))
        else {
            return;
        };
        let Some(place) = find(at) else { return };
        let here = self.ask(view, place);
        let mut words: Vec<String> = here
            .layers
            .iter()
            .rev()
            .filter(|x| x.amount > 0.05)
            .map(|x| format!("{} {:.0}%", x.id, x.amount * 100.0))
            .collect();
        words.push(
            if here.piece.is_some_and(|x| x.edge > 0.0) {
                "piece"
            } else if here.piece.is_some() {
                "joint"
            } else {
                "base"
            }
            .to_string(),
        );
        let painter = ui.painter_at(response.response.rect);
        painter.text(response.response.rect.left_bottom() + Vec2::new(8.0, -8.0), Align2::LEFT_BOTTOM, words.join(", "), FontId::proportional(12.0), Color32::from_rgb(250, 235, 190));
    }

    // a picture of the project becomes a mark at the nearest spot that has a name, moved from it to where it was dropped
    fn drop_picture(&mut self, file: &mut SurfaceFile, view: &LaidView, path: &str, project: &std::path::Path, at: Option<[f32; 3]>) -> bool {
        let is_picture = std::path::Path::new(path)
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| ["png", "jpg", "jpeg"].contains(&x.to_lowercase().as_str()));
        let (true, Some(at)) = (is_picture, at) else { return false };
        let name = std::path::Path::new(path)
            .strip_prefix(project)
            .map(|x| x.to_string_lossy().replace('\\', "/"))
            .unwrap_or(path.to_string());
        let stem = std::path::Path::new(path)
            .file_stem()
            .map_or("mark".to_string(), |x| x.to_string_lossy().to_string());
        let mut mark = PartFile::layer(&SurfaceFile::new_id(&file.layers, &stem), LayerType::Mark);
        let mut set = |field: &str, value: Setting| mark.settings.insert(field.to_string(), value);
        set("picture", Setting::Text(name));
        if let Some((spot, offset)) = nearest_spot(view.surface.place(), at) {
            set("at", Setting::Text(spot));
            set("offset", Setting::Numbers(offset.map(|x| (x * 100.0).round() / 100.0).to_vec()));
        }
        file.layers.push(mark);
        self.selection = Selection::Layer(file.layers.len() - 1);
        self.alone = None;
        true
    }

    fn empty(&mut self, ui: &mut Ui, rect: Rect, file: &mut SurfaceFile) -> bool {
        let mut changed = false;
        let area = Rect::from_center_size(rect.center(), Vec2::new(320.0, 220.0));
        ui.painter().rect_filled(area, 6.0, ui.visuals().panel_fill);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area.shrink(12.0)), |ui| {
            ui.vertical_centered(|ui| {
                ui.label("Nothing is laid yet. Lay a pattern, or start from an example.");
                ui.add_space(6.0);
                if ui.button("+ Lay slabs").clicked() {
                    file.pattern
                        .settings
                        .insert("kind".to_string(), Setting::Text("slabs".to_string()));
                    changed |= lists_panel::apply(self, file, SurfaceAction::Select(Selection::Pattern));
                    changed = true;
                }
                ui.add_space(4.0);
                for pair in STARTING_POINTS.chunks(2) {
                    ui.columns(2, |columns| {
                        for (ui, (name, text)) in columns.iter_mut().zip(pair) {
                            if ui.button(*name).clicked() {
                                *file = SurfaceFile::read(text).0;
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

// the named spot nearest a place on the same wall, column or floor, and how far across and down from it the place is
fn nearest_spot(place: &Place, at: [f32; 3]) -> Option<(String, [f32; 2])> {
    let mut found: Vec<(String, [f32; 2])> = vec![];
    let mut on_wall = false;
    for face in &place.faces {
        let d = [0, 1, 2].map(|i| at[i] - face.foot[i]);
        let out = face.out();
        let along = d[0] * face.along[0] + d[2] * face.along[1];
        let reach = if face.skin.is_some() { 2.0 } else { 0.05 };
        if (d[0] * out[0] + d[2] * out[1]).abs() < reach && (0.0..=face.width).contains(&along) && d[1] > 0.01 {
            on_wall = true;
            found.extend(
                face.spots
                    .iter()
                    .map(|x| (x.name.clone(), [along - x.at[0], x.at[1] - d[1]])),
            );
        }
    }
    for column in &place.columns {
        let d = [at[0] - column.foot[0], at[2] - column.foot[2]];
        let radius = column.girth() / std::f32::consts::TAU;
        if (d[0].hypot(d[1]) - radius).abs() < 0.1 && at[1] - column.foot[1] > 0.01 {
            on_wall = true;
            // round it from its first corner, which is toward +x, the way its picture runs
            let round = (-d[1].atan2(d[0])).rem_euclid(std::f32::consts::TAU) * radius;
            found.extend(
                column
                    .spots
                    .iter()
                    .map(|x| (x.name.clone(), [round - x.at[0], x.at[1] - at[1] + column.foot[1]])),
            );
        }
    }
    if !on_wall {
        for shape in place.space.iter().flat_map(|x| &x.shapes) {
            found.extend(
                shape
                    .points
                    .iter()
                    .map(|p| (shape.name.clone(), [at[0] - p[0], at[2] - p[1]])),
            );
        }
    }
    found
        .into_iter()
        .min_by(|a, b| a.1[0].hypot(a.1[1]).total_cmp(&b.1[0].hypot(b.1[1])))
}
