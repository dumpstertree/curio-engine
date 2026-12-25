//! The 3D view.
use crate::shown::Shown;
use crate::{BuiltView, PileEditor, Selection, ViewMode, handles, scenery};
use curio_editor_api::egui::{Color32, FontId, Rect, Ui, Vec2};
use curio_editor_api::{Asset, Drawing, DrawnMesh, ViewOptions};
use piles_core::{HeapShape, Hold, PileFile, STARTING_POINTS, ShapeType, Surroundings};
use std::hash::{DefaultHasher, Hash, Hasher};

impl PileEditor {
    /// True when the file changed.
    pub(crate) fn centre(&mut self, ui: &mut Ui, asset: &mut Asset, pile: &mut PileFile, view: &BuiltView, reduced: bool) -> bool {
        let size = ui.available_size().max(Vec2::splat(80.0));
        let Some(viewer) = asset.view.as_deref_mut() else {
            ui.label("The 3D view needs the GPU, which the editor could not open");
            return false;
        };
        let built = &view.built;
        let level = match self.distance {
            Some(d) => built.levels.iter().rposition(|x| d >= x.from).unwrap_or(0),
            None => self.level,
        };
        let opened = self.opened.is_some();
        // stepping goes through every piece, so at full detail
        let level = if reduced || self.step.is_some() || opened { 0 } else { level };
        self.picked = self.picked.filter(|x| *x < built.placed.len());
        let shown = Shown {
            piece: self.selection.piece(),
            picked: self.picked,
            alone: self.alone.filter(|_| !opened),
            steps: self.step,
            opened,
            part: self.selection.part(),
        };
        let around = self.surroundings(pile);
        let mut meshes = view.drawing(level, self.mode, &shown);
        // the camera is framed on the pile alone, not on the ground and the figure, for the one frame it moves in
        if !self.frame_next || meshes.is_empty() {
            meshes.extend(self.scenery(pile, view, &around));
        } else {
            ui.ctx().request_repaint();
        }
        let mut options = ViewOptions::new(&match self.opened {
            Some(i) => format!("{}#parts{i}", asset.path.display()),
            None => asset.path.to_string_lossy().to_string(),
        });
        options.frame = std::mem::take(&mut self.frame_next);
        options.turntable = self.turntable;
        options.lines = self.game_look.then_some(self.lines);
        options.distance = self.distance.filter(|_| !opened);
        options.light = Some((self.sun, self.light_colour));
        options.wireframe = self.mode == ViewMode::Wireframe;
        let response = viewer.show(ui, size, &Drawing { meshes, moving: false }, &options);
        let rect = response.response.rect;
        match response.picked {
            Some(object) if object < scenery::SCENERY => {
                if let Some(i) = self.opened {
                    self.selection = Selection::Part(i, object);
                } else if let Some(piece) = built.placed.get(object) {
                    self.selection = Selection::Piece(piece.piece);
                    self.picked = Some(object);
                }
            }
            Some(_) => self.picked = None,
            None => {}
        }
        self.picked_text(ui, rect, view);
        let mut changed = false;
        match self.selection {
            Selection::Pile("Heap") if !opened && !pile.pieces.is_empty() => {
                changed |= handles::heap(ui, pile, &around, built.scale, self.seed, &*response.to_screen);
            }
            Selection::Part(i, n) if opened => {
                if let Some(part) = pile.pieces.get_mut(i).and_then(|x| x.parts.get_mut(n)) {
                    changed |= handles::part(ui, part, built, &*response.to_screen);
                }
            }
            _ => {}
        }
        if pile.pieces.is_empty() {
            changed |= self.empty(ui, rect, pile);
        }
        changed
    }

    // the clicked piece in words
    fn picked_text(&self, ui: &Ui, rect: Rect, view: &BuiltView) {
        let Some(piece) = self
            .picked
            .filter(|_| self.opened.is_none())
            .and_then(|x| view.built.placed.get(x))
        else {
            return;
        };
        let holds: Vec<String> = piece
            .holds
            .iter()
            .map(|x| match x {
                Hold::Ground => "the ground".to_string(),
                Hold::Core => "the mound inside".to_string(),
                Hold::Wall => "a wall".to_string(),
                Hold::Piece(n) => view
                    .built
                    .placed
                    .get(*n)
                    .map_or(String::new(), |x| x.id.clone()),
            })
            .collect();
        let little = if piece.is_shaky() { ", and by very little" } else { "" };
        let text = format!("{}, {:.2} m: held by {}{little}", piece.id, piece.size, holds.join(", "));
        let at = rect.left_bottom() + Vec2::new(10.0, -10.0);
        let galley = ui
            .painter()
            .layout(text, FontId::proportional(12.0), Color32::from_gray(220), rect.width() - 30.0);
        let area = Rect::from_min_size(at - Vec2::new(0.0, galley.size().y), galley.size());
        ui.painter()
            .rect_filled(area.expand(5.0), 3.0, Color32::from_black_alpha(190));
        ui.painter()
            .galley(area.min, galley, Color32::from_gray(220));
    }

    fn empty(&mut self, ui: &mut Ui, rect: Rect, pile: &mut PileFile) -> bool {
        let mut changed = false;
        let area = Rect::from_center_size(rect.center(), Vec2::new(300.0, 210.0));
        ui.painter().rect_filled(area, 6.0, ui.visuals().panel_fill);
        ui.allocate_new_ui(curio_editor_api::egui::UiBuilder::new().max_rect(area.shrink(12.0)), |ui| {
            ui.vertical_centered(|ui| {
                ui.label("No pieces yet. Add one, or start from an example.");
                ui.add_space(6.0);
                if ui.button("+ Add stones").clicked() {
                    changed |= self.apply(pile, crate::PieceAction::AddPiece(ShapeType::Stone));
                    self.frame_next = true;
                }
                ui.add_space(4.0);
                for pair in STARTING_POINTS.chunks(2) {
                    ui.columns(2, |columns| {
                        for (ui, (name, text)) in columns.iter_mut().zip(pair) {
                            if ui.button(*name).clicked() {
                                *pile = PileFile::read(text).0;
                                self.frame_next = true;
                                self.frame_strip = true;
                                changed = true;
                            }
                        }
                    });
                }
            });
        });
        changed
    }

    pub(crate) fn surroundings(&self, pile: &PileFile) -> Surroundings {
        if self.opened.is_some() {
            return Surroundings::default();
        }
        self.on.surroundings(pile.number("heap.width") * 0.5)
    }

    // what stands round the pile, kept between frames so the editor does not upload it again each time
    fn scenery(&mut self, pile: &PileFile, view: &BuiltView, around: &Surroundings) -> Vec<DrawnMesh> {
        let outline = self.selection == Selection::Pile("Heap") && self.opened.is_none();
        let built = &view.built;
        let reach = built.width().max(pile.number("heap.width")) * 0.5;
        // in steps, so the ground does not flicker as a slider is dragged
        let reach = (reach * 4.0).ceil() / 4.0;
        let heap = ["heap.width", "heap.long", "heap.height", "heap.outline", "heap.profile"].map(|x| format!("{:?}", pile.get(x)));
        let mut key = DefaultHasher::new();
        (reach.to_bits(), self.figure, outline.then_some(&heap), &heap[0], self.on as u8, self.opened.is_some(), built.scale.to_bits(), self.seed).hash(&mut key);
        let key = key.finish();
        if self.scenery.0 != key {
            let mut meshes = scenery::ground((reach * 1.4).clamp(0.4, 60.0), around);
            if self.figure && self.opened.is_none() {
                meshes.push(scenery::figure(reach + 0.5, around));
            }
            if outline {
                meshes.push(scenery::heap(&HeapShape::new(pile, built.scale, self.seed), around));
            }
            meshes.extend(scenery::walls(&around.walls));
            self.scenery = (key, meshes);
        }
        self.scenery.1.clone()
    }
}
