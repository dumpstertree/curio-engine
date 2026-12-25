use crate::built_cache::BuiltCache;
use crate::models::Models;
use crate::pieces_panel::{self, PanelState};
use crate::{BuiltView, PieceAction, Selection, StandOn, ViewMode};
use curio_editor_api::egui::{self, Key, Modifiers, Ui};
use curio_editor_api::{Asset, AssetEditor, DrawnMesh};
use piles_core::{Fix, Level, ModelMesh, PieceFile, PileFile, PileOptions, STARTING_POINTS};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// Designs `.pile` files: the pieces and the inspector beside a live 3D view of the file as it is being edited.
pub struct PileEditor {
    parsed: Option<(u64, PileFile, Vec<Fix>)>,
    shown: String,
    pub(crate) selection: Selection,
    pub(crate) alone: Option<usize>,
    renaming: Option<(Selection, String)>,
    // kept while the project is open, so a piece can be pasted into another pile
    clipboard: Option<PieceFile>,
    /// The `parts` piece shown on its own.
    pub(crate) opened: Option<usize>,
    /// The placed piece that was clicked.
    pub(crate) picked: Option<usize>,
    pub(crate) step: Option<usize>,
    pub(crate) seed: u64,
    pub(crate) on: StandOn,
    pub(crate) level: usize,
    pub(crate) distance: Option<f32>,
    pub(crate) mode: ViewMode,
    pub(crate) game_look: bool,
    pub(crate) lines: u32,
    pub(crate) turntable: bool,
    pub(crate) figure: bool,
    pub(crate) sun: [f32; 3],
    pub(crate) light_colour: [f32; 3],
    pub(crate) cache: BuiltCache,
    last_change: f64,
    last_build: f32,
    pub(crate) frame_next: bool,
    pub(crate) frame_strip: bool,
    pub(crate) strip_text: u64,
    pub(crate) models: Models,
    // those the open file names, and a number that changes with what is in them
    in_use: (Vec<(String, ModelMesh)>, u64),
    pub(crate) scenery: (u64, Vec<DrawnMesh>),
}

impl Default for PileEditor {
    fn default() -> PileEditor {
        PileEditor {
            parsed: None,
            shown: String::new(),
            selection: Selection::default(),
            alone: None,
            renaming: None,
            clipboard: None,
            opened: None,
            picked: None,
            step: None,
            seed: 1,
            on: StandOn::Flat,
            level: 0,
            distance: None,
            mode: ViewMode::Lit,
            game_look: false,
            lines: 270,
            turntable: false,
            figure: true,
            sun: [0.4, 0.8, 0.45],
            light_colour: [1.0, 0.97, 0.9],
            cache: BuiltCache::default(),
            last_change: -10.0,
            last_build: 0.0,
            frame_next: true,
            frame_strip: true,
            strip_text: 0,
            models: Models::default(),
            in_use: (vec![], 0),
            scenery: (0, vec![]),
        }
    }
}

pub fn text_hash(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

impl PileEditor {
    fn pile(&mut self, asset: &Asset) -> (PileFile, Vec<Fix>) {
        let hash = text_hash(asset.text);
        if self.parsed.as_ref().is_none_or(|(h, ..)| *h != hash) {
            let (pile, fixes) = PileFile::read(asset.text);
            self.parsed = Some((hash, pile, fixes));
        }
        let (_, pile, fixes) = self.parsed.as_ref().unwrap();
        (pile.clone(), fixes.clone())
    }

    fn save(&mut self, asset: &mut Asset, pile: &PileFile, now: f64) {
        let text = pile.write();
        if text != *asset.text {
            *asset.text = text;
            self.last_change = now;
        }
    }

    /// What the inspector shows.
    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Stands the pile on something else in the view.
    pub fn stand_on(&mut self, on: StandOn) {
        self.on = on;
    }

    /// How the view draws it.
    pub fn show_as(&mut self, mode: ViewMode) {
        self.mode = mode;
    }

    /// Shows only the first `steps` pieces that were put down, or all.
    pub fn step_to(&mut self, steps: Option<usize>) {
        self.step = steps;
    }

    /// Does to the file what the lists do when `action` is picked there.
    pub fn act(&mut self, asset: &mut Asset, action: PieceAction) {
        self.opened(&asset.path.to_string_lossy());
        let (mut pile, _) = self.pile(asset);
        if self.apply(&mut pile, action) {
            self.save(asset, &pile, 0.0);
        }
    }

    pub(crate) fn apply(&mut self, pile: &mut PileFile, action: PieceAction) -> bool {
        self.with_panel(|state| pieces_panel::apply(pile, action, state))
    }

    // the lists' state, and the view framed again when another piece is opened or closed
    fn with_panel(&mut self, run: impl FnOnce(&mut PanelState) -> bool) -> bool {
        let opened = self.opened;
        let mut state = PanelState {
            selection: &mut self.selection,
            alone: &mut self.alone,
            renaming: &mut self.renaming,
            clipboard: &mut self.clipboard,
            opened: &mut self.opened,
        };
        let changed = run(&mut state);
        if opened != self.opened {
            self.frame_next = true;
            self.step = None;
            self.picked = None;
        }
        changed
    }

    // another file is another pile, with nothing chosen in it yet
    fn opened(&mut self, path: &str) {
        if self.shown != path {
            self.shown = path.to_string();
            self.selection = Selection::default();
            self.alone = None;
            self.renaming = None;
            self.opened = None;
            self.picked = None;
            self.step = None;
            self.level = 0;
            self.frame_next = true;
            self.frame_strip = true;
        }
    }

    // undo or an edit of the file's text may have taken away what was chosen
    fn still_there(&mut self, pile: &PileFile) {
        let there = |x: Selection| match x {
            Selection::Pile(_) => true,
            Selection::Piece(i) => i < pile.pieces.len(),
            Selection::Part(i, n) => pile.pieces.get(i).is_some_and(|x| n < x.parts.len()),
        };
        if !there(self.selection) {
            self.selection = self
                .selection
                .piece()
                .map(Selection::Piece)
                .filter(|x| there(*x))
                .unwrap_or_default();
        }
        self.alone = self.alone.filter(|i| *i < pile.pieces.len());
        if self.opened.is_some_and(|i| {
            pile.pieces
                .get(i)
                .is_none_or(|x| x.shape != piles_core::ShapeType::Parts)
        }) {
            self.opened = None;
            self.frame_next = true;
        }
    }

    /// The pile `seed` builds, kept so it is built once. `reduced` builds only a cheaper level, for the strip and while a
    /// slider is dragged.
    pub(crate) fn built(&mut self, pile: &PileFile, text: u64, seed: u64, reduced: bool) -> Rc<BuiltView> {
        let options = PileOptions {
            seed,
            surroundings: self.surroundings(pile),
            models: self.in_use.0.clone(),
            quick: reduced,
            ..Default::default()
        };
        let key = self.key(text, seed, reduced);
        self.cache.get(key, || {
            if !reduced {
                return piles_core::build(pile, &options);
            }
            let mut pile = pile.clone();
            let level = pile
                .levels
                .get(1)
                .or(pile.levels.first())
                .cloned()
                .unwrap_or(Level::defaults()[1].clone());
            pile.levels = vec![level];
            piles_core::build(&pile, &options)
        })
    }

    // the piece whose parts are being worked on, by itself
    fn built_alone(&mut self, pile: &PileFile, text: u64, index: usize) -> Rc<BuiltView> {
        let options = PileOptions {
            seed: self.seed,
            models: self.in_use.0.clone(),
            quick: true,
            ..Default::default()
        };
        let mut key = DefaultHasher::new();
        (text, index, self.seed, "alone").hash(&mut key);
        self.cache
            .get(key.finish(), || piles_core::build_alone(pile, index, &options))
    }

    // what a built pile is kept under: the file's text, the seed, and what the view builds it in
    pub(crate) fn key(&self, text: u64, seed: u64, reduced: bool) -> u64 {
        let mut key = DefaultHasher::new();
        (text, seed, self.on as u8, self.opened.is_some(), reduced, self.in_use.1).hash(&mut key);
        key.finish()
    }

    fn keys(&mut self, ui: &Ui, pile: &mut PileFile) -> bool {
        if ui.memory(|m| m.focused().is_some()) || !ui.rect_contains_pointer(ui.max_rect()) {
            return false;
        }
        let pressed = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
        if pressed(Modifiers::NONE, Key::F) {
            self.frame_next = true;
        }
        let mut actions = vec![];
        if self.selection.piece().is_some() {
            if pressed(Modifiers::NONE, Key::Delete) {
                actions.push(PieceAction::Delete(self.selection));
            }
            if pressed(Modifiers::COMMAND, Key::D) {
                actions.push(PieceAction::Duplicate(self.selection));
            }
        }
        // the window turns the keys for copy and paste into these
        let (copy, paste) = ui.input(|i| (i.events.iter().any(|x| matches!(x, egui::Event::Copy)), i.events.iter().any(|x| matches!(x, egui::Event::Paste(_)))));
        if copy && self.selection.piece().is_some() {
            actions.push(PieceAction::Copy(self.selection));
        }
        if paste {
            actions.push(PieceAction::Paste);
        }
        actions
            .into_iter()
            .fold(false, |changed, x| self.apply(pile, x) || changed)
    }
}

impl AssetEditor for PileEditor {
    fn extensions(&self) -> &[&str] {
        &["pile"]
    }

    fn starting_points(&self) -> Vec<(String, String)> {
        let mut out = vec![("Empty".to_string(), "format: 1\npieces: []\n".to_string())];
        out.extend(
            STARTING_POINTS
                .iter()
                .map(|(name, text)| (name.to_string(), text.to_string())),
        );
        out
    }

    fn show(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(&asset.path.to_string_lossy());
        let now = ui.input(|i| i.time);
        let (mut pile, fixes) = self.pile(asset);
        self.still_there(&pile);
        let text = text_hash(asset.text);
        self.models.list(asset.project, false);
        self.in_use = self.models.get(asset.project, &pile.model_names());
        let dragging = ui.input(|i| i.pointer.any_down()) && now - self.last_change < 0.6;
        let reduced = dragging && self.last_build > 0.03 && self.opened.is_none();
        let view = match self.opened {
            Some(i) => self.built_alone(&pile, text, i),
            None => self.built(&pile, text, self.seed, reduced),
        };
        if !reduced {
            self.last_build = view.built.seconds;
        }
        let mut changed = self.keys(ui, &mut pile);
        self.toolbar(ui, view.levels());
        ui.separator();
        // the strip and readouts take their place first, so the view gets what is left and never pushes them out
        egui::TopBottomPanel::bottom("pile_bottom")
            .resizable(true)
            .default_height(200.0)
            .height_range(120.0..=400.0)
            .show_inside(ui, |ui| {
                if self.opened.is_some() {
                    ui.label("Drag the squares to move the chosen part and the dots to turn it; the pale square sizes it. Click a part to choose it.");
                    self.readouts(ui, &pile, &view, &fixes);
                    return;
                }
                self.steps(ui, &pile, &view);
                egui::ScrollArea::both()
                    .id_salt("pile_bottom")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            changed |= self.strip(ui, asset, &mut pile, text, dragging);
                            ui.separator();
                            ui.vertical(|ui| self.readouts(ui, &pile, &view, &fixes));
                        });
                    });
            });
        egui::SidePanel::left("pile_pieces")
            .resizable(true)
            .default_width(230.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("pile_pieces")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        changed |= self.with_panel(|state| pieces_panel::show(ui, &mut pile, &view.built, state));
                    });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| changed |= self.centre(ui, asset, &mut pile, &view, reduced));
        if changed {
            self.save(asset, &pile, now);
        }
    }

    fn show_inspector(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(&asset.path.to_string_lossy());
        let now = ui.input(|i| i.time);
        let (mut pile, _) = self.pile(asset);
        self.still_there(&pile);
        if self.inspector(ui, &mut pile) {
            self.save(asset, &pile, now);
        }
    }
}
