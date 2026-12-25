use crate::field_widgets::field_row;
use crate::grown_cache::GrownCache;
use crate::layers_panel::{self, PanelState};
use crate::scenery::{self, SCENERY};
use crate::{GrownView, Selection, ViewMode};
use curio_core::AssetCommon;
use curio_editor_api::egui::{self, Color32, RichText, Ui, Vec2};
use curio_editor_api::{Asset, AssetEditor, Drawing, DrawnMesh, ViewOptions};
use ext_rendering::{WindClock, WindSettings};
use plants::{PictureAsset, PlantAsset};
use plants_core::{Crown, FIELDS, Fix, GrowOptions, LayerFile, LayerType, Level, PlantFile, PlantState, STARTING_POINTS, Setting, Surroundings, test_corner};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

const STRIP: usize = 6;
const LEVEL_NAMES: [&str; 6] = ["Full", "Reduced", "Far", "Level 4", "Level 5", "Level 6"];

/// Designs `.plant` files: the layers and the inspector beside a live 3D view of the file as it is being edited.
pub struct PlantEditor {
    parsed: Option<(u64, PlantFile, Vec<Fix>)>,
    shown: String,
    selection: Selection,
    alone: Option<Vec<usize>>,
    renaming: Option<(Vec<usize>, String)>,
    // kept while the project is open, so a layer can be pasted into another plant
    clipboard: Option<LayerFile>,
    seed: u64,
    state: String,
    level: usize,
    distance: Option<f32>,
    mode: ViewMode,
    game_look: bool,
    lines: u32,
    turntable: bool,
    walls: [bool; 4],
    figure: bool,
    sun: [f32; 3],
    light_colour: [f32; 3],
    wind: WindSettings,
    blown: WindClock,
    cache: GrownCache,
    last_change: f64,
    last_grow: f32,
    frame_next: bool,
    strip_text: u64,
    drawing_crown: bool,
    pictures: Vec<(String, plants_core::Picture)>,
    // the file's text the pictures were read for
    pictures_for: u64,
    scenery: (u64, Vec<DrawnMesh>),
}

impl Default for PlantEditor {
    fn default() -> PlantEditor {
        PlantEditor {
            parsed: None,
            shown: String::new(),
            selection: Selection::default(),
            alone: None,
            renaming: None,
            clipboard: None,
            seed: 1,
            state: String::new(),
            level: 0,
            distance: None,
            mode: ViewMode::Lit,
            game_look: false,
            lines: 270,
            turntable: false,
            walls: [true; 4],
            figure: true,
            sun: [0.4, 0.8, 0.45],
            light_colour: [1.0, 0.97, 0.9],
            wind: WindSettings::default(),
            blown: WindClock::default(),
            cache: GrownCache::default(),
            last_change: -10.0,
            last_grow: 0.0,
            frame_next: true,
            strip_text: 0,
            drawing_crown: false,
            pictures: vec![],
            pictures_for: 0,
            scenery: (0, vec![]),
        }
    }
}

fn text_hash(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// Where the layer `id` is in the tree.
fn path_of(layers: &[LayerFile], id: &str) -> Option<Vec<usize>> {
    for (i, layer) in layers.iter().enumerate() {
        if layer.id == id {
            return Some(vec![i]);
        }
        if let Some(mut rest) = path_of(&layer.layers, id) {
            rest.insert(0, i);
            return Some(rest);
        }
    }
    None
}

impl PlantEditor {
    fn plant(&mut self, asset: &Asset) -> (PlantFile, Vec<Fix>) {
        let hash = text_hash(asset.text);
        if self.parsed.as_ref().is_none_or(|(h, ..)| *h != hash) {
            let (plant, fixes) = PlantFile::read(asset.text);
            self.parsed = Some((hash, plant, fixes));
        }
        let (_, plant, fixes) = self.parsed.as_ref().unwrap();
        (plant.clone(), fixes.clone())
    }

    fn save(&mut self, asset: &mut Asset, plant: &PlantFile, now: f64) {
        let text = plant.write();
        if text != *asset.text {
            *asset.text = text;
            self.last_change = now;
        }
    }

    /// What the inspector shows.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Does to the file what the layers panel does when `action` is picked there.
    pub fn act(&mut self, asset: &mut Asset, action: crate::LayerAction) {
        let (mut plant, _) = self.plant(asset);
        let mut state = PanelState {
            selection: &mut self.selection,
            alone: &mut self.alone,
            renaming: &mut self.renaming,
            clipboard: &mut self.clipboard,
        };
        if layers_panel::apply(&mut plant, action, &mut state) {
            self.save(asset, &plant, 0.0);
        }
    }

    fn opened(&mut self, path: &str) {
        if self.shown != path {
            self.shown = path.to_string();
            self.selection = Selection::default();
            self.alone = None;
            self.renaming = None;
            self.state.clear();
            self.level = 0;
            self.frame_next = true;
        }
    }

    fn options(&self, plant: &PlantFile, seed: u64) -> GrowOptions {
        let climbs = plant.layers.iter().any(|x| x.kind == LayerType::Climber);
        let surfaces = if climbs { test_corner(self.walls) } else { vec![] };
        GrowOptions {
            seed,
            state: (!self.state.is_empty()).then(|| self.state.clone()),
            surroundings: Surroundings { surfaces, ..Default::default() },
            pictures: self.pictures.clone(),
            ..Default::default()
        }
    }

    // the pictures of the artist's the file names, read from the project as a game reads them from its assets
    fn read_pictures(&mut self, plant: &PlantFile, project: &std::path::Path, text: u64) {
        if self.pictures_for == text {
            return;
        }
        self.pictures_for = text;
        let names = PlantAsset::new(plant.clone()).picture_names();
        self.pictures = names
            .into_iter()
            .filter_map(|name| {
                std::fs::read(project.join(&name))
                    .ok()
                    .map(|bits| (name, PictureAsset::from_bits(&bits).picture))
            })
            .filter(|(_, p)| p.width > 0)
            .collect();
    }

    /// The plant `seed` grows, kept so it is grown once. `reduced` grows only a cheaper level, for while a slider is dragged.
    fn grown(&mut self, plant: &PlantFile, text: u64, seed: u64, reduced: bool) -> Arc<GrownView> {
        let mut options = self.options(plant, seed);
        let key = self.key(text, seed, reduced);
        let mut plant = plant.clone();
        if reduced {
            plant.levels = vec![
                plant
                    .levels
                    .get(1)
                    .or(plant.levels.first())
                    .cloned()
                    .unwrap_or(Level::defaults()[1].clone()),
            ];
            options.quick = true;
        }
        self.cache.get(key, || plants_core::grow(&plant, &options))
    }

    // what a grown plant is kept under: the file's text, the seed, and what the view grows it in
    fn key(&self, text: u64, seed: u64, reduced: bool) -> u64 {
        let mut key = DefaultHasher::new();
        (
            text,
            seed,
            &self.state,
            self.walls,
            reduced,
            self.pictures
                .iter()
                .map(|(n, p)| (n, p.width, p.height))
                .collect::<Vec<_>>(),
        )
            .hash(&mut key);
        key.finish()
    }

    // what stands round the plant, kept between frames so the editor does not upload it again each time
    fn scenery(&mut self, plant: &PlantFile, crown_radius: f32) -> Vec<DrawnMesh> {
        let outline = self.selection == Selection::Plant("Crown");
        let mut key = DefaultHasher::new();
        (crown_radius.to_bits(), self.figure, self.walls, outline, text_hash(&plant.write())).hash(&mut key);
        let key = key.finish();
        if self.scenery.0 != key {
            let mut meshes = vec![scenery::ground((crown_radius + 1.5).clamp(2.0, 30.0))];
            if self.figure {
                meshes.push(scenery::figure(crown_radius + 1.0));
            }
            let crown = Crown::new(plant, plant.value("crown.height").value, plant.value("crown.width").value, plant.value("crown.base").value);
            if outline && crown.is_on() {
                meshes.push(scenery::crown(&crown, plant.value("scale").value));
            }
            meshes.extend(scenery::corner(&self.options(plant, 1).surroundings.surfaces));
            self.scenery = (key, meshes);
        }
        self.scenery.1.clone()
    }

    fn toolbar(&mut self, ui: &mut Ui, plant: &mut PlantFile, levels: usize) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Frame")
                .on_hover_text("Frame the plant")
                .clicked()
            {
                self.frame_next = true;
            }
            ui.checkbox(&mut self.turntable, "Turntable");
            ui.separator();
            ui.label("Seed");
            if ui.small_button("<").clicked() {
                self.seed = self.seed.saturating_sub(1).max(1);
            }
            ui.add(egui::DragValue::new(&mut self.seed).range(1..=u32::MAX as u64));
            if ui.small_button(">").clicked() {
                self.seed += 1;
            }
            if ui
                .button("Shuffle")
                .on_hover_text("Another seed at random")
                .clicked()
            {
                self.seed = (text_hash(&format!("{}{}", self.seed, ui.input(|i| i.time))) % 100_000) + 1;
            }
            ui.separator();
            ui.label("State");
            egui::ComboBox::from_id_salt("plant_state")
                .selected_text(if self.state.is_empty() { "as designed" } else { self.state.as_str() })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.state, String::new(), "as designed");
                    for state in &plant.states {
                        ui.selectable_value(&mut self.state, state.name.clone(), &state.name);
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Level");
            let name = |i: usize| LEVEL_NAMES.get(i).copied().unwrap_or("Level").to_string();
            let mut level = self.level.min(levels.saturating_sub(1));
            egui::ComboBox::from_id_salt("plant_level")
                .selected_text(if self.distance.is_some() { "by distance".to_string() } else { name(level) })
                .show_ui(ui, |ui| {
                    for i in 0..levels {
                        let flat = matches!(plant.get("flat_from"), Setting::Maybe(Some(_))) && i == levels - 1;
                        if ui
                            .selectable_label(level == i && self.distance.is_none(), if flat { "Flat picture".to_string() } else { name(i) })
                            .clicked()
                        {
                            level = i;
                            self.distance = None;
                        }
                    }
                });
            self.level = level;
            let mut by_distance = self.distance.is_some();
            if ui
                .checkbox(&mut by_distance, "Distance")
                .on_hover_text("Sees the plant from this far, at the level the game draws there")
                .changed()
            {
                self.distance = by_distance.then_some(8.0);
                self.frame_next = !by_distance;
            }
            if let Some(d) = &mut self.distance {
                ui.add(
                    egui::Slider::new(d, 1.0..=120.0)
                        .logarithmic(true)
                        .suffix(" m"),
                );
            }
            ui.separator();
            ui.add(egui::Slider::new(&mut self.wind.strength, 0.0..=1.0).text("Wind"))
                .on_hover_text("How hard the wind blows in this view: a game has its own. 0 is still");
            ui.separator();
            egui::ComboBox::from_id_salt("plant_view")
                .selected_text(self.mode.name())
                .show_ui(ui, |ui| {
                    for mode in ViewMode::ALL {
                        ui.selectable_value(&mut self.mode, mode, mode.name());
                    }
                });
            ui.checkbox(&mut self.game_look, "Game look")
                .on_hover_text("Draws at the game's low resolution, where a plant that looks fine large may turn to noise");
            if self.game_look {
                ui.add(
                    egui::DragValue::new(&mut self.lines)
                        .range(60..=1080)
                        .suffix(" lines"),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.figure, "Figure");
            ui.label("Sun");
            for x in &mut self.sun {
                ui.add(egui::DragValue::new(x).speed(0.02).range(-1.0..=1.0));
            }
            ui.color_edit_button_rgb(&mut self.light_colour)
                .on_hover_text("Light colour");
            if plant.layers.iter().any(|x| x.kind == LayerType::Climber) {
                ui.separator();
                for (on, name) in self
                    .walls
                    .iter_mut()
                    .zip(["Back wall", "Floor", "Side wall", "Ceiling"])
                {
                    ui.checkbox(on, name);
                }
            }
            if let Selection::Plant("Crown") = self.selection {
                if plant.text("crown.outline") == "drawn" {
                    ui.separator();
                    ui.checkbox(&mut self.drawing_crown, "Draw the crown")
                        .on_hover_text("Drag the outline's points over the view");
                }
            }
        });
        changed
    }

    fn readouts(&self, ui: &mut Ui, plant: &PlantFile, view: &GrownView, fixes: &[Fix]) {
        let grown = &view.grown;
        egui::Grid::new("plant_readouts")
            .striped(true)
            .show(ui, |ui| {
                for title in ["level", "from", "triangles", "stems", "leaves", "draw calls"] {
                    ui.label(RichText::new(title).small().weak());
                }
                ui.end_row();
                for (i, level) in grown.levels.iter().enumerate() {
                    ui.label(if level.flat { "flat".to_string() } else { LEVEL_NAMES.get(i).copied().unwrap_or("").to_string() });
                    ui.label(format!("{} m", level.from));
                    ui.label(level.stats.triangles.to_string());
                    ui.label(level.stats.stems.to_string());
                    ui.label(level.stats.leaves.to_string());
                    ui.label(level.stats.draw_calls.to_string());
                    ui.end_row();
                }
            });
        ui.label(format!("grown in {:.1} ms · {:.2} m tall · crown {:.2} m across", grown.seconds * 1000.0, grown.height, grown.crown_radius * 2.0));
        let budget = plant.number("max_triangles") as usize;
        if let Some(full) = grown.levels.first().filter(|x| x.stats.triangles > budget) {
            let costliest = full
                .stats
                .layer_triangles
                .iter()
                .enumerate()
                .max_by_key(|x| x.1)
                .map(|(i, n)| (grown.layers.get(i).cloned().unwrap_or_default(), *n));
            let (layer, n) = costliest.unwrap_or_default();
            ui.label(RichText::new(format!("{} triangles is over the budget of {budget}; {layer} costs the most ({n})", full.stats.triangles)).color(Color32::from_rgb(230, 110, 90)));
        }
        let all: Vec<&Fix> = fixes.iter().chain(&grown.fixes).collect();
        if !all.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("{} things were put right", all.len())).color(Color32::from_rgb(230, 190, 100)))
                .id_salt("plant_fixes")
                .show(ui, |ui| {
                    for fix in all {
                        ui.label(RichText::new(fix.to_string()).small());
                    }
                });
        }
    }

    fn strip(&mut self, ui: &mut Ui, asset: &mut Asset, plant: &mut PlantFile, text: u64, dragging: bool) -> bool {
        let mut changed = false;
        if !dragging {
            self.strip_text = text;
        }
        let approved: Vec<u64> = match plant.get("seeds") {
            Setting::Numbers(x) => x.iter().map(|x| *x as u64).collect(),
            _ => vec![],
        };
        let mut seeds: Vec<u64> = approved.clone();
        let mut next = self.seed;
        while seeds.len() < STRIP {
            if !seeds.contains(&next) {
                seeds.push(next);
            }
            next += 1;
        }
        seeds.truncate(STRIP.max(approved.len()).min(12));
        ui.horizontal(|ui| {
            ui.label(RichText::new("Seeds").small().weak())
                .on_hover_text("Judge a design by its worst plant, not its best. Star the good ones to approve them");
            let strip_text = self.strip_text;
            for (i, seed) in seeds.iter().enumerate() {
                ui.vertical(|ui| {
                    let size = Vec2::splat(92.0);
                    if strip_text == text || self.cache.has(self.key(strip_text, *seed, true)) {
                        let view = self.grown(plant, strip_text, *seed, true);
                        let drawing = Drawing {
                            meshes: view.drawing(0, ViewMode::Lit, None, None),
                            moving: false,
                        };
                        let mut options = ViewOptions::new(&format!("{}#strip{i}", asset.path.display()));
                        options.still = true;
                        options.frame = self.frame_next;
                        options.light = Some((self.sun, self.light_colour));
                        if let Some(viewer) = asset.view.as_deref_mut() {
                            if viewer.show(ui, size, &drawing, &options).response.clicked() {
                                self.seed = *seed;
                            }
                        }
                    } else {
                        ui.allocate_exact_size(size, egui::Sense::hover());
                    }
                    ui.horizontal(|ui| {
                        let starred = approved.contains(seed);
                        if ui
                            .selectable_label(*seed == self.seed, seed.to_string())
                            .clicked()
                        {
                            self.seed = *seed;
                        }
                        if ui
                            .small_button(if starred { "★" } else { "☆" })
                            .on_hover_text("Approve this seed")
                            .clicked()
                        {
                            let mut list: Vec<f32> = approved.iter().map(|x| *x as f32).collect();
                            if starred {
                                list.retain(|x| *x as u64 != *seed);
                            } else {
                                list.push(*seed as f32);
                            }
                            plant
                                .settings
                                .insert("seeds".to_string(), Setting::Numbers(list));
                            changed = true;
                        }
                    });
                });
            }
        });
        changed
    }

    // the crown's drawn outline, its points dragged over the view
    fn draw_crown(&mut self, ui: &mut Ui, plant: &mut PlantFile, to_screen: &dyn Fn([f32; 3]) -> Option<egui::Pos2>, scale: f32) -> bool {
        let crown = Crown::new(plant, plant.value("crown.height").value, plant.value("crown.width").value, plant.value("crown.base").value);
        let Setting::Curve(mut curve) = plant.get("crown.drawn") else { return false };
        let point = |u: f32, r: f32| {
            let y = crown.base + crown.height * u;
            let [ax, az] = crown.axis(y);
            to_screen([(ax + r * crown.width * 0.5) * scale, y * scale, az * scale])
        };
        let painter = ui.painter().clone();
        let stroke = egui::Stroke::new(2.0_f32, Color32::from_rgb(240, 210, 120));
        for side in [-1.0, 1.0] {
            let line: Vec<egui::Pos2> = (0..=24)
                .filter_map(|k| point(k as f32 / 24.0, side * curve.at(k as f32 / 24.0)))
                .collect();
            painter.add(egui::Shape::line(line, stroke));
        }
        let (Some(origin), Some(across), Some(up)) = (point(0.0, 0.0), point(0.0, 1.0), point(1.0, 0.0)) else { return false };
        let (per_width, per_height) = ((across.x - origin.x).abs().max(1.0), (origin.y - up.y).abs().max(1.0));
        let mut changed = false;
        for (i, p) in curve.points.iter_mut().enumerate() {
            let Some(at) = point(p[0], p[1]) else { continue };
            let response = ui.interact(egui::Rect::from_center_size(at, Vec2::splat(14.0)), ui.id().with(("crown_point", i)), egui::Sense::drag());
            painter.circle_filled(at, if response.hovered() { 6.0 } else { 4.5 }, Color32::from_rgb(250, 235, 190));
            if response.dragged() {
                let d = response.drag_delta();
                p[1] = (p[1] + d.x / per_width).clamp(0.0, 4.0);
                p[0] = (p[0] - d.y / per_height).clamp(0.0, 1.0);
                changed = true;
            }
        }
        if changed {
            curve.tidy();
            plant
                .settings
                .insert("crown.drawn".to_string(), Setting::Curve(curve));
        }
        changed
    }
}

impl AssetEditor for PlantEditor {
    fn extensions(&self) -> &[&str] {
        &["plant"]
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
        let now = ui.input(|i| i.time);
        let (mut plant, fixes) = self.plant(asset);
        let text = text_hash(asset.text);
        self.read_pictures(&plant, asset.project, text);
        let dragging = ui.input(|i| i.pointer.any_down()) && now - self.last_change < 0.6;
        let reduced = dragging && self.last_grow > 0.03;
        let view = self.grown(&plant, text, self.seed, reduced);
        if !reduced {
            self.last_grow = view.grown.seconds;
        }
        let mut changed = self.toolbar(ui, &mut plant, view.levels());
        ui.separator();
        // the strip and readouts take their place first, so the view gets what is left and never pushes them out
        egui::TopBottomPanel::bottom("plant_bottom")
            .resizable(true)
            .default_height(190.0)
            .height_range(120.0..=400.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("plant_bottom")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            changed |= self.strip(ui, asset, &mut plant, text, dragging);
                            ui.separator();
                            ui.vertical(|ui| self.readouts(ui, &plant, &view, &fixes));
                        });
                    });
            });
        egui::SidePanel::left("plant_layers")
            .resizable(true)
            .default_width(230.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("plant_layers")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let state = PanelState {
                            selection: &mut self.selection,
                            alone: &mut self.alone,
                            renaming: &mut self.renaming,
                            clipboard: &mut self.clipboard,
                        };
                        changed |= layers_panel::show(ui, &mut plant, state);
                    });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| {
                ui.vertical(|ui| {
                    let size = ui.available_size().max(Vec2::splat(80.0));
                    let Some(viewer) = asset.view.as_deref_mut() else {
                        ui.label("The 3D view needs the GPU, which the editor could not open");
                        return;
                    };
                    let grown = &view.grown;
                    let chosen = match &self.selection {
                        Selection::Layer(path) => plant
                            .layer_at(path)
                            .and_then(|x| grown.layers.iter().position(|id| *id == x.id))
                            .map(|x| x as u16),
                        _ => None,
                    };
                    let alone: Option<Vec<u16>> = self
                        .alone
                        .as_ref()
                        .and_then(|path| plant.layer_at(path))
                        .map(|layer| {
                            layer
                                .walk()
                                .iter()
                                .filter_map(|(x, _)| grown.layers.iter().position(|id| *id == x.id))
                                .map(|x| x as u16)
                                .collect()
                        });
                    let level = match self.distance {
                        Some(d) => grown.levels.iter().rposition(|x| d >= x.from).unwrap_or(0),
                        None => self.level,
                    };
                    let level = if reduced { 0 } else { level.min(view.levels().saturating_sub(1)) };
                    let mut meshes = view.drawing(level, self.mode, chosen, alone.as_deref());
                    meshes.extend(self.scenery(&plant, grown.crown_radius));
                    let mut options = ViewOptions::new(&asset.path.to_string_lossy());
                    options.frame = std::mem::take(&mut self.frame_next);
                    options.turntable = self.turntable;
                    options.lines = self.game_look.then_some(self.lines);
                    options.distance = self.distance;
                    options.light = Some((self.sun, self.light_colour));
                    self.blown.advance(now, &self.wind);
                    options.wind = self.blown.uniform(&self.wind);
                    let moving = self.wind.strength > 0.0 && !matches!(self.mode, ViewMode::Wireframe | ViewMode::Wind);
                    if !moving {
                        // the edges are drawn over it where it stands
                        options.wind = Default::default();
                    }
                    options.wireframe = self.mode == ViewMode::Wireframe;
                    let response = viewer.show(ui, size, &Drawing { meshes, moving }, &options);
                    if let Some(object) = response.picked.filter(|x| *x < SCENERY) {
                        if let Some(path) = grown
                            .layers
                            .get(object)
                            .and_then(|id| path_of(&plant.layers, id))
                        {
                            self.selection = Selection::Layer(path);
                        }
                    }
                    if self.drawing_crown && self.selection == Selection::Plant("Crown") && plant.text("crown.outline") == "drawn" {
                        let scale = plant.value("scale").value;
                        changed |= self.draw_crown(ui, &mut plant, &*response.to_screen, scale);
                    }
                });
            });
        if changed {
            self.save(asset, &plant, now);
        }
    }

    fn show_inspector(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(&asset.path.to_string_lossy());
        let now = ui.input(|i| i.time);
        let (mut plant, _) = self.plant(asset);
        let mut changed = false;
        match self.selection.clone() {
            Selection::Layer(path) => {
                let Some(layer) = plant.layer_at_mut(&path) else {
                    ui.label("No layer chosen");
                    return;
                };
                ui.label(RichText::new(format!("{}   ({})", layer.title().to_uppercase(), layer.kind.name())).strong());
                ui.horizontal(|ui| {
                    ui.label("name");
                    changed |= ui.text_edit_singleline(&mut layer.name).changed();
                });
                ui.label(
                    RichText::new(format!("id {}: its seeds are drawn from this", layer.id))
                        .small()
                        .weak(),
                );
                changed |= ui.checkbox(&mut layer.on, "on").changed();
                let kind = layer.kind;
                let mut groups: Vec<&str> = vec![];
                for field in FIELDS.iter().filter(|x| x.takes(Some(kind))) {
                    if !groups.contains(&field.group) {
                        groups.push(field.group);
                    }
                }
                for (i, group) in groups.into_iter().enumerate() {
                    let fields: Vec<_> = FIELDS
                        .iter()
                        .filter(|x| x.takes(Some(kind)) && x.group == group)
                        .collect();
                    let used = fields.iter().any(|f| layer.settings.contains_key(f.name));
                    egui::CollapsingHeader::new(RichText::new(group).strong())
                        .id_salt(("plant_group", group))
                        .default_open(used || i == 0)
                        .show(ui, |ui| {
                            for field in fields {
                                changed |= field_row(ui, &layer.id, field, &mut layer.settings);
                            }
                        });
                }
            }
            Selection::Plant(group) => {
                ui.label(RichText::new(group.to_uppercase()).strong());
                let fields: Vec<_> = FIELDS
                    .iter()
                    .filter(|x| x.takes(None) && x.group == group && x.name != "format")
                    .collect();
                for field in fields {
                    changed |= field_row(ui, "plant", field, &mut plant.settings);
                }
                if group == "Detail levels" {
                    changed |= levels(ui, &mut plant.levels);
                }
                if group == "Age and state" {
                    changed |= states(ui, &mut plant.states);
                }
            }
        }
        if changed {
            self.save(asset, &plant, now);
        }
    }
}

fn levels(ui: &mut Ui, levels: &mut Vec<Level>) -> bool {
    let mut changed = false;
    let mut remove = None;
    egui::Grid::new("plant_levels").show(ui, |ui| {
        for title in ["", "from m", "leaves", "skip under m", "sides", "shadows", ""] {
            ui.label(RichText::new(title).small().weak());
        }
        ui.end_row();
        for (i, level) in levels.iter_mut().enumerate() {
            ui.label(LEVEL_NAMES.get(i).copied().unwrap_or(""));
            changed |= ui
                .add_enabled(
                    i > 0,
                    egui::DragValue::new(&mut level.from)
                        .speed(0.5)
                        .range(0.0..=10_000.0),
                )
                .on_hover_text("Metres from the camera it takes over at")
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut level.leaves)
                        .speed(0.01)
                        .range(0.01..=1.0),
                )
                .on_hover_text("Share of leaves kept; those left grow to cover for the rest")
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut level.skip_under)
                        .speed(0.005)
                        .range(0.0..=10.0),
                )
                .on_hover_text("Stems thinner than this are left out")
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut level.sides)
                        .speed(0.01)
                        .range(0.01..=1.0),
                )
                .on_hover_text("Share of the stem sides kept")
                .changed();
            changed |= ui.checkbox(&mut level.casts_shadows, "").changed();
            if i > 0 && ui.small_button("✕").clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        levels.remove(i);
        changed = true;
    }
    if levels.len() < 6 && ui.small_button("+ level").clicked() {
        let last = levels
            .last()
            .cloned()
            .unwrap_or(Level::defaults()[0].clone());
        levels.push(Level {
            from: last.from * 2.0 + 10.0,
            leaves: last.leaves * 0.5,
            skip_under: last.skip_under * 2.0 + 0.02,
            sides: (last.sides * 0.7).max(0.3),
            casts_shadows: last.casts_shadows,
        });
        changed = true;
    }
    changed
}

fn states(ui: &mut Ui, states: &mut Vec<PlantState>) -> bool {
    let mut changed = false;
    ui.label(
        RichText::new("Named states a game can ask for")
            .small()
            .weak(),
    );
    let mut remove = None;
    for (i, state) in states.iter_mut().enumerate() {
        egui::CollapsingHeader::new(state.name.clone())
            .id_salt(("plant_state_row", i))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("name");
                    changed |= ui.text_edit_singleline(&mut state.name).changed();
                    if ui.small_button("✕").clicked() {
                        remove = Some(i);
                    }
                });
                for field in PlantState::FIELDS {
                    ui.horizontal(|ui| {
                        let mut value = state.get(field);
                        let mut on = value.is_some();
                        if ui.checkbox(&mut on, field).changed() {
                            value = on.then_some(1.0);
                            changed = true;
                        }
                        if let Some(v) = &mut value {
                            changed |= ui.add(egui::Slider::new(v, 0.0..=1.0)).changed();
                        }
                        state.set(field, value);
                    });
                }
            });
    }
    if let Some(i) = remove {
        states.remove(i);
        changed = true;
    }
    if ui.small_button("+ state").clicked() {
        states.push(PlantState {
            name: format!("state {}", states.len() + 1),
            ..Default::default()
        });
        changed = true;
    }
    changed
}
