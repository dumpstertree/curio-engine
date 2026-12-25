use crate::known::Known;
use crate::laid_cache::LaidCache;
use crate::laid_view::LaidView;
use crate::project_files::{ProjectFiles, path_of};
use crate::try_places::{HEIGHT, TRY_PLACES, try_place};
use crate::{Selection, StandOn, SurfaceAction, ViewMode, lists_panel};
use curio_editor_api::egui::{self, Key, Modifiers, Ui};
use curio_editor_api::{Asset, AssetEditor};
use placement_core::{PlacementFile, Space};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use surfaces_core::{Face, Fix, Floor, Follows, OWN_MAPS, PartFile, Picture, Place, STARTING_POINTS, Skin, Surface, SurfaceFile, SurfaceOptions};

// metres of the floor that shows whether anything repeats
const WIDE: f32 = 48.0;

/// Opens `.surface` files: the layers, the pattern, the base and the inspector beside a live 3D view of a corner of a room.
pub struct SurfaceEditor {
    parsed: Option<(u64, SurfaceFile, Vec<Fix>)>,
    shown: String,
    pub(crate) selection: Selection,
    /// The piece that was clicked, by its number.
    pub(crate) piece: Option<u64>,
    pub(crate) alone: Option<usize>,
    pub(crate) renaming: Option<(usize, String)>,
    // kept while the project is open, so a layer can be pasted into another surface
    pub(crate) clipboard: Option<PartFile>,
    pub(crate) seed: u64,
    /// The sample place or the `.space` it is tried in.
    pub(crate) place_name: String,
    pub(crate) on: StandOn,
    pub(crate) files: ProjectFiles,
    pub(crate) mode: ViewMode,
    /// The map laid over the view; empty for none.
    pub(crate) map: String,
    /// Shows a wide floor from high up, where a repeat would be plain.
    pub(crate) wide: bool,
    /// What a layer would follow, while its menu is open, and the time it last was.
    pub(crate) follows: Option<(Follows, f64)>,
    pub(crate) texels: f32,
    pub(crate) game_look: bool,
    pub(crate) lines: u32,
    pub(crate) figure: bool,
    pub(crate) sun: [f32; 3],
    pub(crate) light_colour: [f32; 3],
    pub(crate) cache: LaidCache,
    pub(crate) known: Known,
    last_change: f64,
    pub(crate) frame_next: bool,
    pub(crate) camera: ([f32; 3], [f32; 3]),
    pub(crate) strip_text: u64,
    // the place as it was last put together, by what it was made from
    place: Option<(u64, Place)>,
    place_fixes: Vec<Fix>,
    read_space: Option<(String, Option<std::time::SystemTime>, Arc<Space>, Vec<Fix>)>,
    pictures: Vec<(String, Picture)>,
}

impl Default for SurfaceEditor {
    fn default() -> SurfaceEditor {
        SurfaceEditor {
            parsed: None,
            shown: String::new(),
            selection: Selection::default(),
            piece: None,
            alone: None,
            renaming: None,
            clipboard: None,
            seed: 1,
            place_name: TRY_PLACES[0].to_string(),
            on: StandOn::default(),
            files: ProjectFiles::default(),
            mode: ViewMode::Lit,
            map: String::new(),
            wide: false,
            follows: None,
            texels: 32.0,
            game_look: false,
            lines: 270,
            figure: false,
            sun: [0.45, 0.75, 0.5],
            light_colour: [1.0, 0.97, 0.9],
            cache: LaidCache::default(),
            known: Known::default(),
            last_change: -10.0,
            frame_next: true,
            camera: ([4.0, 1.65, 6.5], [1.5, 0.8, 1.2]),
            strip_text: 0,
            place: None,
            place_fixes: vec![],
            read_space: None,
            pictures: vec![],
        }
    }
}

pub fn text_hash(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

impl SurfaceEditor {
    fn file(&mut self, asset: &Asset) -> (SurfaceFile, Vec<Fix>) {
        let hash = text_hash(asset.text);
        if self.parsed.as_ref().is_none_or(|(h, ..)| *h != hash) {
            let (file, fixes) = SurfaceFile::read(asset.text);
            self.parsed = Some((hash, file, fixes));
        }
        let (_, file, fixes) = self.parsed.as_ref().unwrap();
        (file.clone(), fixes.clone())
    }

    fn save(&mut self, asset: &mut Asset, file: &SurfaceFile, now: f64) {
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

    /// The piece that was clicked and is outlined, by its number.
    pub fn piece(&self) -> Option<u64> {
        self.piece
    }

    /// How the view draws it.
    pub fn show_as(&mut self, mode: ViewMode) {
        self.mode = mode;
    }

    /// Lays a map over the view as a heat map; an empty name takes it away.
    pub fn show_map(&mut self, map: &str) {
        self.map = map.to_string();
    }

    /// Shows a wide floor from high up, where a repeat would be plain.
    pub fn check_repeats(&mut self, on: bool) {
        self.wide = on;
        self.frame_next = true;
    }

    /// Tries the surface in another place, a sample's name or the path of a `.space` file in the project, on all or part of
    /// it.
    pub fn try_on(&mut self, place: &str, on: StandOn) {
        self.place_name = place.to_string();
        self.on = on;
        self.piece = None;
        self.frame_next = true;
    }

    /// Does to the file what the list does when `action` is picked there.
    pub fn act(&mut self, asset: &mut Asset, action: SurfaceAction) {
        self.opened(&asset.path.to_string_lossy());
        let (mut file, _) = self.file(asset);
        if lists_panel::apply(self, &mut file, action) {
            self.save(asset, &file, 0.0);
        }
    }

    // another file is another surface, with nothing chosen in it yet
    fn opened(&mut self, path: &str) {
        if self.shown != path {
            self.shown = path.to_string();
            self.selection = Selection::default();
            self.piece = None;
            self.alone = None;
            self.renaming = None;
            self.frame_next = true;
        }
    }

    // undo or an edit of the file's text may have taken away what was chosen
    fn still_there(&mut self, file: &SurfaceFile) {
        let count = file.layers.len();
        if self.selection.layer().is_some_and(|i| i >= count) {
            self.selection = Selection::default();
        }
        self.alone = self.alone.filter(|i| *i < count);
        self.renaming = self.renaming.take().filter(|x| x.0 < count);
    }

    // the space of the project called `name`, and what was wrong with it
    fn space(&mut self, project: &Path, name: &str) -> (Arc<Space>, Vec<Fix>) {
        let path = path_of(project, name);
        let changed = std::fs::metadata(&path).and_then(|x| x.modified()).ok();
        if let Some(x) = self
            .read_space
            .as_ref()
            .filter(|x| x.0 == name && x.1 == changed)
        {
            return (x.2.clone(), x.3.clone());
        }
        let (space, fixes) = match std::fs::read_to_string(&path) {
            Ok(text) => {
                let (space, fixes) = Space::read(&text);
                (space, fixes.into_iter().map(|x| Fix::new(&x.at, x.what)).collect())
            }
            Err(e) => (Space::new(12, 12, 0.5), vec![Fix::new(name, format!("could not be opened ({e}); showing an empty room"))]),
        };
        let space = Arc::new(space);
        self.read_space = Some((name.to_string(), changed, space.clone(), fixes.clone()));
        (space, fixes)
    }

    // puts together the place it is tried in, with every other file the surface names
    fn look_round(&mut self, file: &SurfaceFile, project: &Path) {
        self.files.list(project, false);
        let name = file.text("placement");
        let (placement, placement_version) = self.files.placement(project, &name);
        let (pictures, pictures_version) = self.files.pictures(project, &file.picture_names());
        let mesh = match &self.on {
            StandOn::Mesh(name) => self.files.models(project, &[name.clone()]),
            _ => (vec![], 0),
        };
        let place_name = self.place_name.clone();
        let sample = try_place(&place_name);
        let mut fixes = vec![];
        let mut space_at = 0;
        let base = match sample {
            Some(x) => x,
            None => {
                let (space, wrong) = self.space(project, &place_name);
                fixes = wrong;
                space_at = Arc::as_ptr(&space) as usize;
                Place::of_space(space, HEIGHT)
            }
        };
        if placement.is_none() && !name.is_empty() && !path_of(project, &name).is_file() {
            fixes.push(Fix::new("placement", format!("there is no `{name}`; its maps are left out")));
        }
        self.place_fixes = fixes;
        self.pictures = pictures;
        let mut key = DefaultHasher::new();
        (&place_name, space_at, &self.on, self.wide, &name).hash(&mut key);
        (placement_version, pictures_version, mesh.1).hash(&mut key);
        let key = key.finish();
        if self.place.as_ref().is_none_or(|x| x.0 != key) {
            let place = self.put_together(base, placement, mesh.0);
            self.know(&place);
            self.place = Some((key, place));
        }
        self.known.pictures = self.files.pictures.clone();
        self.known.placements = self.files.placements.clone();
    }

    fn put_together(&self, mut place: Place, placement: Option<Arc<PlacementFile>>, mesh: Vec<(String, surfaces_core::ModelMesh)>) -> Place {
        if let (Some(file), Some(space)) = (&placement, &place.space) {
            place.placed = Some(Arc::new(file.place(space, 1)));
            place.map_seed = Some(1);
        }
        place.placement = placement;
        if self.wide {
            return Place {
                floors: vec![Floor::new([0.0; 2], [WIDE; 2], 0.0)],
                ..Place::default()
            };
        }
        if let Some((_, model)) = mesh.into_iter().next() {
            let skin = Skin::from_model(&model);
            let [width, height] = skin.size().map(|x| x.max(0.1));
            let mut face = Face::new([0.0; 3], [1.0, 0.0], width, height);
            // whatever the design names is on it, where the room has it
            for spot in place.faces.iter().flat_map(|x| &x.spots) {
                let mut spot = spot.clone();
                spot.at = [spot.at[0].min(width * 0.8), spot.at[1].min(height * 0.6)];
                face.spots.push(spot);
            }
            face.skin = Some(Arc::new(skin));
            place.faces = vec![face];
            place.floors.clear();
            place.columns.clear();
        }
        place
    }

    fn know(&mut self, place: &Place) {
        let mut maps: Vec<String> = place
            .space
            .iter()
            .flat_map(|x| x.maps.keys().cloned())
            .collect();
        maps.extend(
            place
                .placement
                .iter()
                .flat_map(|x| x.maps.iter().map(|m| m.id.clone())),
        );
        maps.extend(place.placed.iter().flat_map(|x| x.traces.keys().cloned()));
        let tidy = |list: &mut Vec<String>| {
            list.retain(|x| !x.is_empty());
            list.sort();
            list.dedup();
        };
        tidy(&mut maps);
        self.known.maps = OWN_MAPS.iter().map(|x| x.to_string()).chain(maps).collect();
        self.known.shapes = place
            .space
            .iter()
            .flat_map(|x| x.shapes.iter().map(|x| x.name.clone()))
            .collect();
        let mut spots = self.known.shapes.clone();
        spots.extend(
            place
                .faces
                .iter()
                .flat_map(|x| &x.spots)
                .chain(place.columns.iter().flat_map(|x| &x.spots))
                .map(|x| x.name.clone()),
        );
        spots.extend(
            place
                .placed
                .iter()
                .flat_map(|x| x.items.iter().map(|x| x.rule.clone())),
        );
        tidy(&mut spots);
        self.known.spots = spots;
    }

    pub(crate) fn key(&self, text: u64, seed: u64, age: Option<f32>, texels: f32) -> u64 {
        let mut key = DefaultHasher::new();
        (text, seed, age.map(f32::to_bits), texels.to_bits(), &self.map, self.alone).hash(&mut key);
        self.place.as_ref().map(|x| x.0).hash(&mut key);
        key.finish()
    }

    /// The surface as it is `age` old, or as the file says, kept so it is made once.
    pub(crate) fn laid(&mut self, file: &SurfaceFile, text: u64, age: Option<f32>, texels: f32) -> Rc<LaidView> {
        let key = self.key(text, self.seed, age, texels);
        let options = SurfaceOptions {
            seed: self.seed,
            texels,
            age,
            over: matches!(self.on, StandOn::Mesh(_)) && !self.wide,
            lift: if matches!(self.on, StandOn::Mesh(_)) { 0.01 } else { 0.0 },
            pictures: self.pictures.clone(),
            shown_map: self.map.clone(),
            ..Default::default()
        };
        let place = self.place.as_ref().map(|x| x.1.clone()).unwrap_or_default();
        let on = if self.wide { StandOn::Floor } else { self.on.clone() };
        let alone = self.alone;
        self.cache.get(key, || {
            let mut file = file.clone();
            if let Some(alone) = alone {
                file.layers
                    .iter_mut()
                    .enumerate()
                    .for_each(|(i, x)| x.on = i == alone);
            }
            LaidView::new(Surface::new(&file, &place, &options), &on)
        })
    }

    /// Texels to a metre, fewer for a wide floor.
    pub(crate) fn fine(&self) -> f32 {
        if self.wide { self.texels.min(16.0) } else { self.texels }
    }

    fn keys(&mut self, ui: &Ui, file: &mut SurfaceFile) -> bool {
        if ui.memory(|m| m.focused().is_some()) || !ui.rect_contains_pointer(ui.max_rect()) {
            return false;
        }
        let pressed = |modifiers, key| ui.input_mut(|i| i.consume_key(modifiers, key));
        if pressed(Modifiers::NONE, Key::F) {
            self.frame_next = true;
        }
        let mut actions = vec![];
        let chosen = self.selection.layer();
        if let Some(i) = chosen {
            if pressed(Modifiers::NONE, Key::Delete) {
                actions.push(SurfaceAction::Delete(i));
            }
            if pressed(Modifiers::COMMAND, Key::D) {
                actions.push(SurfaceAction::Duplicate(i));
            }
        }
        // the window turns the keys for copy and paste into these
        let (copy, paste) = ui.input(|i| (i.events.iter().any(|x| matches!(x, egui::Event::Copy)), i.events.iter().any(|x| matches!(x, egui::Event::Paste(_)))));
        if let (true, Some(i)) = (copy, chosen) {
            actions.push(SurfaceAction::Copy(i));
        }
        if paste {
            actions.push(SurfaceAction::Paste);
        }
        actions
            .into_iter()
            .fold(false, |changed, x| lists_panel::apply(self, file, x) || changed)
    }
}

impl AssetEditor for SurfaceEditor {
    fn extensions(&self) -> &[&str] {
        &["surface"]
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
        fixes.extend(self.place_fixes.iter().cloned());
        let text = text_hash(asset.text);
        let dragging = ui.input(|i| i.pointer.any_down()) && now - self.last_change < 0.6;
        let view = self.laid(&file, text, None, self.fine());
        let mut changed = self.keys(ui, &mut file);
        changed |= self.toolbar(ui, &mut file);
        ui.separator();
        // the strip and readouts take their place first, so the view gets what is left and never pushes them out
        egui::TopBottomPanel::bottom("surface_bottom")
            .resizable(true)
            .default_height(180.0)
            .height_range(120.0..=400.0)
            .show_inside(ui, |ui| {
                self.cost(ui, &view);
                egui::ScrollArea::both()
                    .id_salt("surface_bottom")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            changed |= self.ages(ui, asset, &mut file, text, dragging);
                            ui.separator();
                            ui.vertical(|ui| self.put_right(ui, &view, &fixes));
                        });
                    });
            });
        egui::SidePanel::left("surface_lists")
            .resizable(true)
            .default_width(210.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("surface_lists")
                    .auto_shrink(false)
                    .show(ui, |ui| changed |= lists_panel::show(ui, self, &mut file));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| changed |= self.centre(ui, asset, &mut file, &view, now));
        if changed {
            self.save(asset, &file, now);
        }
    }

    fn show_inspector(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(&asset.path.to_string_lossy());
        let now = ui.input(|i| i.time);
        let (mut file, _) = self.file(asset);
        self.still_there(&file);
        if self.inspector(ui, &mut file, now) {
            self.save(asset, &file, now);
        }
    }
}
