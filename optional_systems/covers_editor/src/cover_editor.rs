use crate::ground_look::GroundLook;
use crate::grown_cache::GrownCache;
use crate::known::Known;
use crate::project_files::{ProjectFiles, path_of};
use crate::spaces::Spaces;
use crate::{CoverAction, GrownView, Selection, ViewMode, lists_panel};
use covers_core::placement_core::Space;
use covers_core::{Colour, Cover, CoverFile, CoverOptions, Fix, Ground, ModelMesh, PartFile, Picture, STARTING_POINTS, Setting, TILE};
use curio_editor_api::egui::{self, Key, Modifiers, Ui};
use curio_editor_api::{Asset, AssetEditor};
use ext_rendering::{WindClock, WindSettings};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

/// Opens `.cover` files: the layers, the fields and the inspector beside a live 3D view of a wide piece of ground.
pub struct CoverEditor {
    parsed: Option<(u64, CoverFile, Vec<Fix>)>,
    shown: String,
    pub(crate) selection: Selection,
    pub(crate) alone: Option<usize>,
    pub(crate) renaming: Option<(Selection, String)>,
    // kept while the project is open, so a layer can be pasted into another cover
    pub(crate) clipboard: Option<PartFile>,
    /// The layer one element of which is shown on its own.
    pub(crate) close_up: Option<usize>,
    pub(crate) seed: u64,
    pub(crate) spaces: Spaces,
    pub(crate) files: ProjectFiles,
    pub(crate) mode: ViewMode,
    /// Shows near and far detail beside each other, the far as it is this many metres away.
    pub(crate) split: Option<f32>,
    pub(crate) game_look: bool,
    pub(crate) lines: u32,
    pub(crate) figure: bool,
    /// Whether the cover is shown over a chosen field's heat map.
    pub(crate) over_field: bool,
    pub(crate) sun: [f32; 3],
    pub(crate) light_colour: [f32; 3],
    pub(crate) wind: WindSettings,
    pub(crate) blown: WindClock,
    pub(crate) cache: GrownCache,
    pub(crate) known: Known,
    last_change: f64,
    pub(crate) frame_next: bool,
    /// Where the camera is to be put next, and what it looks at.
    pub(crate) place: Option<([f32; 3], [f32; 3])>,
    /// Where it was last, on the ground and at a single element.
    pub(crate) camera: ([f32; 3], [f32; 3]),
    pub(crate) strip_text: u64,
    // the space, what was wrong with it, and what the open file names
    pub(crate) space: Option<Arc<Space>>,
    space_fixes: Vec<Fix>,
    ground: Ground,
    models: Vec<(String, ModelMesh)>,
    pictures: Vec<(String, Picture)>,
    // a number that changes with any of those
    around: u64,
}

impl Default for CoverEditor {
    fn default() -> CoverEditor {
        CoverEditor {
            parsed: None,
            shown: String::new(),
            selection: Selection::default(),
            alone: None,
            renaming: None,
            clipboard: None,
            close_up: None,
            seed: 1,
            spaces: Spaces::default(),
            files: ProjectFiles::default(),
            mode: ViewMode::Lit,
            split: None,
            game_look: false,
            lines: 270,
            figure: false,
            over_field: false,
            sun: [0.4, 0.8, 0.45],
            light_colour: [1.0, 0.97, 0.9],
            wind: WindSettings::default(),
            blown: WindClock::default(),
            cache: GrownCache::default(),
            known: Known::default(),
            last_change: -10.0,
            frame_next: true,
            place: None,
            camera: ([0.0, 1.65, -9.0], [0.0; 3]),
            strip_text: 0,
            space: None,
            space_fixes: vec![],
            ground: Ground::default(),
            models: vec![],
            pictures: vec![],
            around: 0,
        }
    }
}

pub fn text_hash(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

impl CoverEditor {
    fn file(&mut self, asset: &Asset) -> (CoverFile, Vec<Fix>) {
        let hash = text_hash(asset.text);
        if self.parsed.as_ref().is_none_or(|(h, ..)| *h != hash) {
            let (file, fixes) = CoverFile::read(asset.text);
            self.parsed = Some((hash, file, fixes));
        }
        let (_, file, fixes) = self.parsed.as_ref().unwrap();
        (file.clone(), fixes.clone())
    }

    fn save(&mut self, asset: &mut Asset, file: &CoverFile, now: f64) {
        let text = file.write();
        if text != *asset.text {
            *asset.text = text;
            self.last_change = now;
        }
    }

    /// What the inspector shows.
    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// How the view draws it.
    pub fn show_as(&mut self, mode: ViewMode) {
        self.mode = mode;
    }

    /// Shows near and far detail beside each other, the far as it is `metres` away; none for one view.
    pub fn split_at(&mut self, metres: Option<f32>) {
        self.split = metres;
    }

    /// Tries the cover on another space: a sample's name, or the path of a `.space` file in the project.
    pub fn try_on(&mut self, space: &str) {
        self.spaces.name = space.to_string();
        self.frame_next = true;
    }

    /// Does to the file what the lists do when `action` is picked there.
    pub fn act(&mut self, asset: &mut Asset, action: CoverAction) {
        self.opened(&asset.path.to_string_lossy());
        let (mut file, _) = self.file(asset);
        if lists_panel::apply(self, &mut file, action) {
            self.save(asset, &file, 0.0);
        }
    }

    // another file is another cover, with nothing chosen in it yet
    fn opened(&mut self, path: &str) {
        if self.shown != path {
            self.shown = path.to_string();
            self.selection = Selection::default();
            self.alone = None;
            self.renaming = None;
            self.close_up = None;
            self.frame_next = true;
        }
    }

    // undo or an edit of the file's text may have taken away what was chosen
    fn still_there(&mut self, file: &CoverFile) {
        let there = match self.selection {
            Selection::Cover(_) => true,
            Selection::Layer(i) => i < file.layers.len(),
            Selection::Field(i) => i < file.patterns.len(),
        };
        if !there {
            self.selection = Selection::default();
        }
        self.alone = self.alone.filter(|i| *i < file.layers.len());
        if self.close_up.is_some_and(|i| i >= file.layers.len()) {
            self.close_up = None;
            self.frame_next = true;
        }
    }

    // reads the space and every other file the cover names
    fn look_round(&mut self, file: &CoverFile, project: &Path) {
        self.files.list(project, false);
        let (space, fixes) = self.spaces.get(project);
        let name = file.text("placement");
        let (placement, placement_version) = self.files.placement(project, &name);
        let (models, models_version) = self.files.models(project, &file.model_names());
        let (pictures, pictures_version) = self.files.pictures(project, &file.picture_names());
        self.space_fixes = fixes;
        if placement.is_none() && !name.is_empty() && !path_of(project, &name).is_file() {
            self.space_fixes
                .push(Fix::new("placement", format!("there is no `{name}`; its maps are left out")));
        }
        let mut key = DefaultHasher::new();
        (Arc::as_ptr(&space) as usize, &name, placement_version, models_version, pictures_version).hash(&mut key);
        let key = key.finish();
        if self.around != key || self.space.is_none() {
            let placed = placement
                .as_ref()
                .map(|x| self.spaces.placed(x, &space, key));
            self.ground = Ground {
                placed: placed.clone(),
                placement: placement.clone(),
                map_seed: placement.as_ref().map(|_| 1),
                ..Ground::new(space.clone())
            };
            let mut maps: Vec<String> = space.maps.keys().cloned().collect();
            maps.extend(
                placement
                    .iter()
                    .flat_map(|x| x.maps.iter().map(|m| m.id.clone())),
            );
            maps.extend(placed.iter().flat_map(|x| x.traces.keys().cloned()));
            maps.sort();
            maps.dedup();
            self.known.maps = maps;
            self.known.shapes = space.shapes.iter().map(|x| x.name.clone()).collect();
            self.space = Some(space);
            self.around = key;
        }
        self.models = models;
        self.pictures = pictures;
        self.known.patterns = file.patterns.iter().map(|x| x.id.clone()).collect();
        self.known.models = self.files.models.clone();
        self.known.pictures = self.files.pictures.clone();
        self.known.placements = self.files.placements.clone();
    }

    pub(crate) fn key(&self, text: u64, seed: u64) -> u64 {
        let mut key = DefaultHasher::new();
        (text, seed, self.around, self.game_look.then_some(self.lines)).hash(&mut key);
        key.finish()
    }

    /// The cover `seed` grows, kept so it is grown once.
    pub(crate) fn grown(&mut self, file: &CoverFile, text: u64, seed: u64) -> Rc<GrownView> {
        let key = self.key(text, seed);
        let options = CoverOptions {
            seed,
            lines: if self.game_look { self.lines } else { 1080 },
            pictures: self.pictures.clone(),
            models: self.models.clone(),
            ..Default::default()
        };
        let ground = self.ground.clone();
        let colour: Option<Colour> = match file.get("ground_colour") {
            Setting::Colour(x) => x,
            _ => None,
        };
        self.cache
            .get(key, || GrownView::new(Cover::new(file, &ground, &options), colour))
    }

    // eye height, at the edge of the middle of the ground and looking over it
    fn first_look(&self, cover: &Cover) -> ([f32; 3], [f32; 3]) {
        let Some((lo, hi)) = cover.bounds() else { return self.camera };
        let middle = [0, 1].map(|i| (lo[i] + hi[i]) * 0.5);
        let away = |p: &[f32; 2]| (p[0] - middle[0]).hypot(p[1] - middle[1]);
        // the open place nearest the middle where something grows, by whole tiles
        let target = cover
            .tiles()
            .iter()
            .map(|t| t.map(|x| (x * TILE) as f32 + TILE as f32 * 0.5))
            .filter(|p| cover.is_open(*p))
            .min_by(|a, b| {
                let bare = |p: &[f32; 2]| (cover.at(p[0], p[1]).thick < 0.2) as u8 as f32 * 1000.0 + away(p);
                bare(a).total_cmp(&bare(b))
            })
            .unwrap_or(middle);
        let back = [[0.0, -1.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0]]
            .into_iter()
            .map(|d| [target[0] + d[0] * 7.0, target[1] + d[1] * 7.0])
            .find(|p| cover.is_open(*p))
            .unwrap_or([target[0], target[1] - 7.0]);
        let ground = cover.ground_at(back);
        ([back[0], ground + 1.65, back[1]], [target[0], cover.ground_at(target) + 0.25, target[1]])
    }

    fn keys(&mut self, ui: &Ui, file: &mut CoverFile) -> bool {
        if ui.memory(|m| m.focused().is_some()) || !ui.rect_contains_pointer(ui.max_rect()) {
            return false;
        }
        let pressed = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
        if pressed(Modifiers::NONE, Key::F) {
            self.frame_next = true;
        }
        let mut actions = vec![];
        let chosen = !matches!(self.selection, Selection::Cover(_));
        if chosen {
            if pressed(Modifiers::NONE, Key::Delete) {
                actions.push(CoverAction::Delete(self.selection));
            }
            if pressed(Modifiers::COMMAND, Key::D) {
                actions.push(CoverAction::Duplicate(self.selection));
            }
        }
        // the window turns the keys for copy and paste into these
        let (copy, paste) = ui.input(|i| (i.events.iter().any(|x| matches!(x, egui::Event::Copy)), i.events.iter().any(|x| matches!(x, egui::Event::Paste(_)))));
        if copy && chosen {
            actions.push(CoverAction::Copy(self.selection));
        }
        if paste {
            actions.push(CoverAction::Paste);
        }
        actions
            .into_iter()
            .fold(false, |changed, x| lists_panel::apply(self, file, x) || changed)
    }
}

impl AssetEditor for CoverEditor {
    fn extensions(&self) -> &[&str] {
        &["cover"]
    }

    fn starting_points(&self) -> Vec<(String, String)> {
        let mut out = vec![("Empty".to_string(), "format: 1\nlayers: []\n".to_string())];
        out.extend(
            STARTING_POINTS
                .iter()
                .map(|(name, text)| (name.to_string(), text.to_string())),
        );
        out
    }

    fn show(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(&asset.path.to_string_lossy());
        if asset.view.is_none() {
            ui.label("The 3D view needs the GPU, which the editor could not open");
            return;
        }
        let now = ui.input(|i| i.time);
        let (mut file, mut fixes) = self.file(asset);
        self.still_there(&file);
        self.look_round(&file, asset.project);
        fixes.extend(self.space_fixes.iter().cloned());
        let text = text_hash(asset.text);
        let dragging = ui.input(|i| i.pointer.any_down()) && now - self.last_change < 0.6;
        let view = self.grown(&file, text, self.seed);
        if std::mem::take(&mut self.frame_next) {
            let look = self.first_look(&view.cover);
            self.place = Some(match self.close_up {
                Some(_) => {
                    // the seeds and the cost are still of the ground
                    self.camera = look;
                    self.close_look(&file)
                }
                None => look,
            });
        }
        // worked out once, for the view and for what it costs
        let (tiles, cut) = self.tiles(&file, &view, dragging);
        let built = view.tiles(&tiles);
        let mut changed = self.keys(ui, &mut file);
        self.toolbar(ui, &view, &file);
        ui.separator();
        // the strip and readouts take their place first, so the view gets what is left and never pushes them out
        egui::TopBottomPanel::bottom("cover_bottom")
            .resizable(true)
            .default_height(200.0)
            .height_range(120.0..=400.0)
            .show_inside(ui, |ui| {
                self.cost(ui, &view, &tiles, &built, cut);
                egui::ScrollArea::both()
                    .id_salt("cover_bottom")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            changed |= self.strip(ui, asset, &mut file, &view, text, dragging);
                            ui.separator();
                            ui.vertical(|ui| self.readouts(ui, &file, &tiles, &built, &view.cover.fixes, &fixes));
                        });
                    });
            });
        egui::SidePanel::left("cover_lists")
            .resizable(true)
            .default_width(230.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("cover_lists")
                    .auto_shrink(false)
                    .show(ui, |ui| changed |= lists_panel::show(ui, self, &mut file, &view));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| changed |= self.centre(ui, asset, &mut file, &view, tiles));
        self.cache.end_frame();
        if changed {
            self.save(asset, &file, now);
        }
    }

    fn show_inspector(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(&asset.path.to_string_lossy());
        let now = ui.input(|i| i.time);
        let (mut file, _) = self.file(asset);
        self.still_there(&file);
        if self.inspector(ui, &mut file) {
            self.save(asset, &file, now);
        }
    }
}

impl CoverEditor {
    /// What the ground is painted with, by what is chosen and how the view draws.
    pub(crate) fn ground_look(&self) -> GroundLook {
        match (self.selection, self.mode) {
            (Selection::Field(i), _) => GroundLook::Field(i),
            (_, ViewMode::Thickness) => GroundLook::Thickness,
            _ => GroundLook::Stained,
        }
    }
}
