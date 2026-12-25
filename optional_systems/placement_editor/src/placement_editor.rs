use crate::known::BARS;
use crate::lists_panel::{self, ListState, RowInfo};
use crate::{ColourBy, Job, Known, ListAction, Look, Models, News, Outcome, PlanView, Selection, Spaces, ViewSettings, Worker, colours};
use curio_editor_api::egui::{self, Color32, Key, Modifiers, Ui};
use curio_editor_api::{Asset, AssetEditor, DrawnMesh};
use placement_core::{Fix, Item, ListKind, MapType, NameKind, Owner, Piece, PlacementFile, RuleReport, STARTING_POINTS, Setting, Space, Stop};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

pub(crate) const STRIP: u64 = 6;

/// Designs `.placement` files: the lists and the inspector beside a live view of a space filled from the file as it is
/// being edited.
#[derive(Default)]
pub struct PlacementEditor {
    pub(crate) parsed: Option<(u64, PlacementFile, Vec<Fix>)>,
    shown: String,
    opening: u64,
    pub(crate) selection: Selection,
    pub(crate) view: ViewSettings,
    renaming: Option<(ListKind, String, String)>,
    deleting: Option<(ListKind, String, Vec<String>)>,
    // kept while the project is open, so a rule can be pasted into another file
    clipboard: Option<(ListKind, Piece)>,
    hovered: Option<(ListKind, String)>,
    pub(crate) spaces: Spaces,
    worker: Option<Worker>,
    // the space with the key it was hashed to
    space: Option<(Arc<Space>, u64)>,
    asked: Option<u64>,
    asked_strip: Option<u64>,
    working: Option<u64>,
    pub(crate) outcome: Option<Outcome>,
    pub(crate) strip: Vec<Outcome>,
    pub(crate) failed: Option<String>,
    /// The seed of the chosen placed thing, which it keeps when the space is filled again.
    pub(crate) item: Option<u64>,
    /// The square that was clicked.
    pub(crate) square: Option<usize>,
    pub(crate) plan: PlanView,
    pub(crate) frame_next: bool,
    pub(crate) models: Models,
    pub(crate) scenery: (u64, Vec<DrawnMesh>),
    known: Option<(u64, Arc<Known>)>,
    pub(crate) last_change: f64,
    pub(crate) saved_copy: Option<Result<String, String>>,
}

pub(crate) fn key_of(x: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

impl PlacementEditor {
    pub(crate) fn file(&mut self, asset: &Asset) -> (PlacementFile, Vec<Fix>) {
        let hash = key_of(&*asset.text);
        if self.parsed.as_ref().is_none_or(|(h, ..)| *h != hash) {
            let (file, fixes) = PlacementFile::read(asset.text);
            self.parsed = Some((hash, file, fixes));
        }
        self.parsed
            .as_ref()
            .map(|x| (x.1.clone(), x.2.clone()))
            .unwrap_or_default()
    }

    pub(crate) fn save(&mut self, asset: &mut Asset, file: &PlacementFile, now: f64) {
        let text = file.write();
        if text != *asset.text {
            *asset.text = text;
            self.last_change = now;
        }
    }

    /// What the inspector shows.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// The result on screen.
    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    /// The other seeds, as far as they are filled.
    pub fn seeds(&self) -> &[Outcome] {
        &self.strip
    }

    /// Whether the space is still being filled for the file as it stands.
    pub fn is_working(&self) -> bool {
        self.working.is_some()
    }

    pub fn view_settings(&mut self) -> &mut ViewSettings {
        &mut self.view
    }

    /// Chooses what is at a place in the space, as a click there does.
    pub fn click(&mut self, at: [f32; 2]) {
        let Some(outcome) = &self.outcome else { return };
        let hit = self
            .visible(outcome)
            .filter(|(_, item)| {
                let size = self.look(&outcome.file, &item.thing).size * item.scale;
                // a small thing can still be clicked when it is small on the screen
                let reach = (size / 2.0).max(4.0 / self.plan.zoom.max(1e-6));
                (item.position[0] - at[0]).hypot(item.position[2] - at[1]) <= reach
            })
            .min_by(|a, b| {
                let far = |x: &Item| (x.position[0] - at[0]).hypot(x.position[2] - at[1]);
                far(a.1).total_cmp(&far(b.1))
            })
            .map(|x| (x.1.seed, x.1.rule.clone()));
        let square = outcome.space.square_at(at);
        match hit {
            Some((seed, rule)) => self.choose_item(seed, rule),
            None => {
                self.item = None;
                self.square = square;
            }
        }
    }

    pub(crate) fn choose_item(&mut self, seed: u64, rule: String) {
        self.item = Some(seed);
        self.square = None;
        self.selection = Selection::Piece(ListKind::Rules, rule);
    }

    /// Does to the file what the lists do when `action` is picked there.
    pub fn act(&mut self, asset: &mut Asset, action: ListAction) {
        let (mut file, _) = self.file(asset);
        if lists_panel::apply(&mut file, action, &mut self.list_state()) {
            self.save(asset, &file, 0.0);
        }
    }

    pub(crate) fn list_state(&mut self) -> ListState<'_> {
        ListState {
            selection: &mut self.selection,
            alone: &mut self.view.alone,
            renaming: &mut self.renaming,
            deleting: &mut self.deleting,
            clipboard: &mut self.clipboard,
            hovered: &mut self.hovered,
        }
    }

    fn opened(&mut self, asset: &Asset) {
        let path = asset.path.to_string_lossy();
        if self.shown != path {
            self.shown = path.to_string();
            self.opening += 1;
            self.selection = Selection::default();
            self.view = ViewSettings {
                seed: self.view.seed,
                in_3d: self.view.in_3d,
                strength: self.view.strength,
                colour_by: self.view.colour_by,
                ..Default::default()
            };
            self.renaming = None;
            self.deleting = None;
            self.item = None;
            self.square = None;
            self.outcome = None;
            self.strip.clear();
            self.asked = None;
            self.asked_strip = None;
            self.failed = None;
            self.saved_copy = None;
            self.frame_next = true;
            self.models.forget();
            self.spaces.list(asset.project);
        }
    }

    pub(crate) fn seeds_shown(&self) -> Vec<u64> {
        let first = (self.view.seed.saturating_sub(1) / STRIP) * STRIP + 1;
        (first..first + STRIP).collect()
    }

    /// Asks for what the file, space and seed as they stand give, and takes in what is ready.
    fn refill(&mut self, ui: &Ui, file: &PlacementFile, project: &Path, text: u64, dragging: bool) {
        for news in self
            .worker
            .iter()
            .flat_map(|x| x.news())
            .collect::<Vec<_>>()
        {
            match news {
                News::Filled(x) => {
                    if self.opening == x.opening {
                        self.failed = None;
                        self.outcome = Some(x);
                    }
                }
                News::Strip(x) => {
                    if self.asked_strip == Some(x.key) {
                        self.strip.retain(|s| s.seed != x.seed);
                        self.strip.push(x);
                    }
                }
                News::Finished(key) => {
                    if self.working == Some(key) {
                        self.working = None;
                    }
                }
                News::Failed(x) => self.failed = Some(x),
            }
        }
        let space = self.spaces.get(file, project);
        // hashed only when it is another one: it may be large
        let space_key = match &self.space {
            Some((x, key)) if Arc::ptr_eq(x, &space) => *key,
            before => before.as_ref().map_or(1, |x| x.1 + 1),
        };
        self.space = Some((space.clone(), space_key));
        let key = key_of((text, space_key, self.view.seed));
        let seeds = self.seeds_shown();
        let strip_key = key_of((text, space_key, &seeds));
        let main = self.asked != Some(key);
        // the strip waits until a slider is let go
        let strip = !dragging && self.asked_strip != Some(strip_key);
        if main || strip {
            let job = Job {
                key: if strip { strip_key } else { key },
                opening: self.opening,
                file: Arc::new(file.clone()),
                space,
                // asked again when it is not there yet, as this job may take the place of the one that asked first
                main: (main || self.outcome.as_ref().is_none_or(|x| x.key != key)).then_some((key, self.view.seed)),
                strip: if strip { seeds } else { vec![] },
                cancel: Default::default(),
            };
            self.working = Some(job.key);
            self.asked = Some(key);
            // a strip that was given up is asked for again
            self.asked_strip = strip.then_some(strip_key);
            self.worker.get_or_insert_default().submit(job);
        }
        if self.working.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    /// The report of the rule at the step that is looked at, or of the last rule.
    pub(crate) fn report_shown<'a>(&self, outcome: &'a Outcome) -> Option<&'a RuleReport> {
        let reports = &outcome.placed.reports;
        match self.view.step {
            Some(i) => reports.get(i.min(reports.len().saturating_sub(1))),
            None => self
                .chosen_rule()
                .and_then(|x| outcome.placed.report(x))
                .or(reports.last()),
        }
    }

    pub(crate) fn chosen_rule(&self) -> Option<&str> {
        match &self.selection {
            Selection::Piece(ListKind::Rules, id) => Some(id),
            _ => None,
        }
    }

    pub(crate) fn map_values(&self, outcome: &Outcome, map: &str) -> Option<Arc<Vec<f32>>> {
        self.report_shown(outcome)
            .and_then(|x| x.maps.get(map))
            .or(outcome.maps.get(map))
            .cloned()
    }

    /// The placed things on screen, with their place in the result.
    pub(crate) fn visible<'a>(&'a self, outcome: &'a Outcome) -> impl Iterator<Item = (usize, &'a Item)> {
        let end = match self.view.step {
            Some(i) => outcome
                .placed
                .reports
                .get(i)
                .map_or(usize::MAX, |x| x.items.end),
            None => usize::MAX,
        };
        outcome
            .placed
            .items
            .iter()
            .enumerate()
            .take_while(move |x| x.0 < end)
            .filter(|(_, x)| self.view.alone.as_ref().is_none_or(|a| *a == x.rule))
    }

    pub(crate) fn chosen_item<'a>(&self, outcome: &'a Outcome) -> Option<(usize, &'a Item)> {
        let seed = self.item?;
        outcome
            .placed
            .items
            .iter()
            .enumerate()
            .find(|x| x.1.seed == seed)
    }

    pub(crate) fn look(&self, file: &PlacementFile, thing: &str) -> Look {
        let index = file
            .names(NameKind::Thing)
            .iter()
            .position(|x| x == thing)
            .unwrap_or(0);
        let piece = file
            .find(ListKind::Looks, thing)
            .cloned()
            .unwrap_or(Piece::new(Owner::Look, thing));
        let colour = match piece.get("colour") {
            Setting::Colour(Some(x)) => Color32::from_rgb(x.rgb[0], x.rgb[1], x.rgb[2]),
            _ => colours::nth(index),
        };
        Look {
            colour,
            size: piece.get("size").number(),
            sides: [0, 4, 3, 6, 5][index % 5],
            model: piece.get("model").text().to_string(),
        }
    }

    pub(crate) fn rule_colour(file: &PlacementFile, rule: &str) -> Color32 {
        colours::nth(file.rules.iter().position(|x| x.id == rule).unwrap_or(0))
    }

    /// Looks by the thing's name and colours by rule, worked out once for all the things of a frame.
    pub(crate) fn colouring(&self, outcome: &Outcome) -> impl Fn(&Item) -> (Look, Color32) + use<> {
        let file = &outcome.file;
        let looks: std::collections::HashMap<String, Look> = file
            .names(NameKind::Thing)
            .into_iter()
            .map(|x| (x.clone(), self.look(file, &x)))
            .collect();
        let rules: std::collections::HashMap<String, Color32> = file
            .rules
            .iter()
            .map(|x| (x.id.clone(), PlacementEditor::rule_colour(file, &x.id)))
            .collect();
        let by = self.view.colour_by;
        move |item| {
            let look = looks.get(&item.thing).cloned().unwrap_or(Look {
                colour: Color32::GRAY,
                size: 1.0,
                sides: 0,
                model: String::new(),
            });
            let colour = match by {
                ColourBy::Rule => rules.get(&item.rule).copied().unwrap_or(Color32::GRAY),
                ColourBy::Thing => look.colour,
                ColourBy::Fit => colours::heat(item.score),
            };
            (look, colour)
        }
    }

    /// The colour of a square under the things: what stopped the chosen rule, or the chosen map, or whether it is open.
    pub(crate) fn square_colours<'a>(&'a self, outcome: &'a Outcome) -> impl Fn(usize) -> Color32 + 'a {
        let why = self.why_report(outcome);
        let map = self
            .view
            .map
            .as_ref()
            .and_then(|x| self.map_values(outcome, x));
        move |i| {
            let open = outcome.space.is_open(i);
            let base = if open { Color32::from_gray(66) } else { Color32::from_gray(26) };
            if let Some(report) = why {
                let stop = report.squares.get(i).copied().unwrap_or(Stop::Closed);
                if self.view.only.is_some_and(|x| x != stop) {
                    return base;
                }
                return colours::stop(stop);
            }
            match &map {
                Some(values) => {
                    let heat = colours::heat(values.get(i).copied().unwrap_or(0.0));
                    // closed squares have values too, but nothing goes there
                    colours::mix(base, heat, if open { self.view.strength } else { self.view.strength * 0.35 })
                }
                None => base,
            }
        }
    }

    pub(crate) fn why_report<'a>(&self, outcome: &'a Outcome) -> Option<&'a RuleReport> {
        let shown = self.view.why || self.view.only.is_some();
        self.chosen_rule()
            .filter(|_| shown)
            .and_then(|x| outcome.placed.report(x))
    }

    /// Of everything the ground's colours come from.
    pub(crate) fn ground_key(&self, outcome: &Outcome) -> u64 {
        let v = &self.view;
        key_of((outcome.key, &v.map, v.strength.to_bits(), v.why, v.only, v.step, self.chosen_rule()))
    }

    /// The names and map values for the inspector's widgets.
    pub(crate) fn known(&mut self, file: &PlacementFile) -> Arc<Known> {
        let text = self.parsed.as_ref().map_or(0, |x| x.0);
        let filled = self.outcome.as_ref().map_or(0, |x| x.key);
        let key = key_of((text, filled, self.view.step, self.chosen_rule()));
        if let Some((_, known)) = self.known.as_ref().filter(|x| x.0 == key) {
            return known.clone();
        }
        let mut known = Known::default();
        for kind in [NameKind::Rule, NameKind::Map, NameKind::Area, NameKind::Gathered, NameKind::Thing] {
            known.names.insert(kind, file.names(kind));
        }
        let mut traces: Vec<String> = file
            .rules
            .iter()
            .flat_map(|x| x.get("leaves").amounts())
            .map(|x| x.0)
            .collect();
        traces.sort();
        traces.dedup();
        known.names.insert(NameKind::Trace, traces);
        if let Some((space, _)) = &self.space {
            known
                .names
                .insert(NameKind::Shape, space.shapes.iter().map(|x| x.name.clone()).collect());
            known
                .names
                .insert(NameKind::Tag, space.tags.keys().cloned().collect());
        }
        if let Some(outcome) = &self.outcome {
            for map in &outcome.file.maps {
                let Some(values) = self.map_values(outcome, &map.id) else { continue };
                let mut bars = vec![0; BARS];
                for (i, value) in values.iter().enumerate() {
                    if outcome.space.is_open(i) {
                        bars[((value * BARS as f32) as usize).min(BARS - 1)] += 1;
                    }
                }
                known.bars.insert(map.id.clone(), bars);
            }
        }
        let known = Arc::new(known);
        self.known = Some((key, known.clone()));
        known
    }

    /// Why a rule that is on placed nothing, in a few words.
    fn warning(report: &RuleReport) -> Option<String> {
        if report.placed() > 0 {
            return None;
        }
        Some(match report.main_reason() {
            Some(stop) => format!("Placed nothing. Most of its {} spots were stopped by: {}", report.spots, stop.name()),
            None => "Placed nothing: it has no spots, as the line it goes along is not in this space".to_string(),
        })
    }

    fn lists(&mut self, ui: &mut Ui, file: &mut PlacementFile) -> bool {
        let outcome = self.outcome.clone();
        let looks: Vec<(String, Color32)> = file
            .names(NameKind::Thing)
            .into_iter()
            .map(|x| {
                let colour = self.look(file, &x).colour;
                (x, colour)
            })
            .collect();
        let shown = file.clone();
        let info = |kind: ListKind, id: &str| {
            let placed = outcome.as_ref().map(|x| &x.placed);
            match kind {
                ListKind::Rules => {
                    let report = placed.and_then(|x| x.report(id));
                    RowInfo {
                        count: report.map(|x| x.placed().to_string()).unwrap_or_default(),
                        colour: Some(PlacementEditor::rule_colour(&shown, id)),
                        warning: report.and_then(PlacementEditor::warning),
                    }
                }
                ListKind::Looks => RowInfo {
                    count: placed
                        .map(|x| x.items.iter().filter(|i| i.thing == id).count().to_string())
                        .unwrap_or_default(),
                    colour: looks.iter().find(|x| x.0 == id).map(|x| x.1),
                    warning: None,
                },
                ListKind::Maps => RowInfo {
                    count: shown
                        .find(kind, id)
                        .map(|x| x.owner.word().to_string())
                        .unwrap_or_default(),
                    colour: None,
                    warning: None,
                },
                _ => RowInfo { count: String::new(), colour: None, warning: None },
            }
        };
        lists_panel::show(ui, file, self.list_state(), &info)
    }

    /// Delete, duplicate, copy and paste on what is chosen, and F to frame, unless a text field has the keyboard.
    fn keys(&mut self, ui: &Ui, file: &mut PlacementFile) -> bool {
        if ui.memory(|m| m.focused().is_some()) || !ui.rect_contains_pointer(ui.max_rect()) {
            return false;
        }
        let pressed = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
        if pressed(Modifiers::NONE, Key::F) {
            self.frame_next = true;
        }
        let mut actions = vec![];
        if let Selection::Piece(kind, id) = self.selection.clone() {
            if pressed(Modifiers::NONE, Key::Delete) {
                actions.push(ListAction::Delete(kind, id.clone()));
            }
            if pressed(Modifiers::COMMAND, Key::D) {
                actions.push(ListAction::Duplicate(kind, id.clone()));
            }
            // the window gives these as events of their own, not as keys
            if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) {
                actions.push(ListAction::Copy(kind, id));
                // puts something on the clipboard, without which there is no paste event
                ui.ctx().copy_text("placement".to_string());
            }
        }
        if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))) {
            actions.push(ListAction::Paste);
        }
        let mut changed = false;
        for action in actions {
            changed |= lists_panel::apply(file, action, &mut self.list_state());
        }
        changed
    }

    /// A `game` map of the file that the space does not have.
    pub(crate) fn is_missing(&self, map: &Piece) -> bool {
        map.owner == Owner::Map(MapType::Game) && !self.spaces.supplies(&map.id)
    }
}

impl AssetEditor for PlacementEditor {
    fn extensions(&self) -> &[&str] {
        &["placement"]
    }

    fn starting_points(&self) -> Vec<(String, String)> {
        let empty = ("Empty".to_string(), "format: 1\nrules: []\n".to_string());
        let ready = STARTING_POINTS
            .iter()
            .map(|(name, text)| (name.to_string(), text.to_string()));
        [empty].into_iter().chain(ready).collect()
    }

    fn show(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(asset);
        let now = ui.input(|i| i.time);
        let (mut file, fixes) = self.file(asset);
        let dragging = ui.input(|i| i.pointer.any_down()) && now - self.last_change < 0.6;
        self.refill(ui, &file, asset.project, key_of(&*asset.text), dragging);
        let mut changed = self.keys(ui, &mut file);
        changed |= self.toolbar(ui, &mut file, asset);
        ui.separator();
        // the strip and readouts take their place first, so the view gets what is left and never pushes them out
        egui::TopBottomPanel::bottom("placement_bottom")
            .resizable(true)
            .default_height(190.0)
            .height_range(120.0..=400.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("placement_bottom")
                    .auto_shrink(false)
                    .show(ui, |ui| self.bottom(ui, &fixes));
            });
        egui::SidePanel::left("placement_lists")
            .resizable(true)
            .default_width(230.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("placement_lists")
                    .auto_shrink(false)
                    .show(ui, |ui| changed |= self.lists(ui, &mut file));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| changed |= self.centre(ui, &mut file, asset));
        if changed {
            self.save(asset, &file, now);
        }
    }

    fn show_inspector(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(asset);
        let now = ui.input(|i| i.time);
        let (mut file, _) = self.file(asset);
        if self.inspector(ui, &mut file) {
            self.save(asset, &file, now);
        }
    }
}
