//! The middle of the designer: the toolbar and the space, from above or in 3D.
use crate::lists_panel;
use crate::placement_editor::key_of;
use crate::{ColourBy, ListAction, Outcome, PlacementEditor, colours, space_meshes};
use curio_editor_api::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Ui, Vec2};
use curio_editor_api::{Asset, Drawing, ViewOptions};
use placement_core::{ListKind, PlacementFile, STARTING_POINTS, Stop};

// more things than this are not all drawn in 3D
const MOST_IN_3D: usize = 6000;

impl PlacementEditor {
    pub(crate) fn toolbar(&mut self, ui: &mut Ui, file: &mut PlacementFile, asset: &Asset) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Frame")
                .on_hover_text("Frame the space (F)")
                .clicked()
            {
                self.frame_next = true;
            }
            ui.separator();
            ui.label("Seed");
            if ui.small_button("<").clicked() {
                self.view.seed = self.view.seed.saturating_sub(1).max(1);
            }
            ui.add(egui::DragValue::new(&mut self.view.seed).range(1..=u32::MAX as u64));
            if ui.small_button(">").clicked() {
                self.view.seed += 1;
            }
            if ui
                .button("Shuffle")
                .on_hover_text("Another seed at random")
                .clicked()
            {
                self.view.seed = key_of((self.view.seed, ui.input(|i| i.time).to_bits())) % 100_000 + 1;
            }
            ui.separator();
            ui.label("Space");
            let shown = if file.space.is_empty() { placement_core::EMPTY_SPACE } else { file.space.as_str() }.to_string();
            let combo = egui::ComboBox::from_id_salt("placement_space")
                .selected_text(&shown)
                .show_ui(ui, |ui| {
                    for name in self.spaces.names() {
                        if ui.selectable_label(name == shown, &name).clicked() && name != shown {
                            file.space = name;
                            changed = true;
                            self.frame_next = true;
                            self.square = None;
                        }
                    }
                });
            if combo.response.clicked() {
                self.spaces.list(asset.project);
            }
            if ui
                .button("Save as .space")
                .on_hover_text("Saves this space as a new file beside this one, to draw on. New Space in the Asset tab makes one too")
                .clicked()
            {
                let saved = self.spaces.save_copy(asset.path, asset.project);
                if let Ok(path) = &saved {
                    file.space = path.clone();
                    changed = true;
                }
                self.saved_copy = Some(saved);
            }
            match &self.saved_copy {
                Some(Ok(path)) => {
                    ui.label(RichText::new(format!("saved {path}")).small().weak());
                }
                Some(Err(e)) => {
                    ui.label(
                        RichText::new(format!("not saved: {e}"))
                            .small()
                            .color(colours::WARNING),
                    );
                }
                None => {}
            }
        });
        ui.horizontal_wrapped(|ui| {
            let chosen = self.chosen_rule().is_some();
            let view = &mut self.view;
            ui.selectable_value(&mut view.in_3d, false, "From above");
            ui.selectable_value(&mut view.in_3d, true, "3D");
            ui.separator();
            ui.label("Map");
            egui::ComboBox::from_id_salt("placement_map")
                .selected_text(view.map.as_deref().unwrap_or("none"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut view.map, None, "none");
                    for map in &file.maps {
                        ui.selectable_value(&mut view.map, Some(map.id.clone()), &map.id);
                    }
                });
            if view.map.is_some() {
                ui.add(egui::Slider::new(&mut view.strength, 0.0..=1.0).show_value(false))
                    .on_hover_text("How strongly the map shows");
            }
            ui.separator();
            ui.label("Colour");
            egui::ComboBox::from_id_salt("placement_colour")
                .selected_text(view.colour_by.name())
                .show_ui(ui, |ui| {
                    for x in ColourBy::ALL {
                        ui.selectable_value(&mut view.colour_by, x, x.name());
                    }
                });
            if let Some(outcome) = &self.outcome {
                ui.menu_button("Shapes", |ui| {
                    if outcome.space.shapes.is_empty() {
                        ui.label(RichText::new("This space has no shapes").weak());
                    }
                    for shape in &outcome.space.shapes {
                        let mut on = !view.hidden_shapes.contains(&shape.name);
                        if ui.checkbox(&mut on, &shape.name).changed() {
                            view.hidden_shapes.retain(|x| *x != shape.name);
                            if !on {
                                view.hidden_shapes.push(shape.name.clone());
                            }
                        }
                    }
                });
            }
            if ui
                .add_enabled(chosen, egui::Checkbox::new(&mut view.why, "Why"))
                .on_hover_text("Colours every square by the first thing that stopped the chosen rule there")
                .on_disabled_hover_text("Choose a rule to see what stops it on each square")
                .changed()
            {
                view.only = None;
            }
        });
        // one that was renamed or deleted
        if self
            .view
            .map
            .as_ref()
            .is_some_and(|x| file.find(ListKind::Maps, x).is_none())
        {
            self.view.map = None;
        }
        changed
    }

    pub(crate) fn centre(&mut self, ui: &mut Ui, file: &mut PlacementFile, asset: &mut Asset) -> bool {
        let size = ui.available_size().max(Vec2::splat(80.0));
        let Some(outcome) = self.outcome.clone() else {
            ui.centered_and_justified(|ui| ui.label("Filling the space"));
            return false;
        };
        let rect = if self.view.in_3d {
            match self.in_3d(ui, size, &outcome, asset) {
                Some(rect) => rect,
                None => return false,
            }
        } else {
            self.plan_from_above(ui, size, &outcome)
        };
        self.key(ui, rect, &outcome);
        if self.is_working() && outcome.seconds > 0.25 {
            ui.painter()
                .text(rect.right_top() + Vec2::new(-8.0, 8.0), Align2::RIGHT_TOP, "filling…", FontId::proportional(12.0), ui.visuals().weak_text_color());
        }
        if file.rules.is_empty() {
            return self.empty(ui, rect, file);
        }
        false
    }

    fn empty(&mut self, ui: &mut Ui, rect: Rect, file: &mut PlacementFile) -> bool {
        let mut changed = false;
        let area = Rect::from_center_size(rect.center(), Vec2::new(300.0, 150.0));
        ui.painter().rect_filled(area, 6.0, ui.visuals().panel_fill);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area.shrink(12.0)), |ui| {
            ui.vertical_centered(|ui| {
                ui.label("No rules yet. Add one, or start from an example.");
                ui.add_space(6.0);
                if ui.button("+ Add rule").clicked() {
                    changed |= lists_panel::apply(file, ListAction::AddRule, &mut self.list_state());
                }
                ui.add_space(4.0);
                for pair in STARTING_POINTS.chunks(2) {
                    ui.columns(2, |columns| {
                        for (ui, (name, text)) in columns.iter_mut().zip(pair) {
                            if ui.button(*name).clicked() {
                                *file = PlacementFile::read(text).0;
                                self.frame_next = true;
                                changed = true;
                            }
                        }
                    });
                }
            });
        });
        changed
    }

    fn plan_from_above(&mut self, ui: &mut Ui, size: Vec2, outcome: &Outcome) -> Rect {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_gray(16));
        let space = &outcome.space;
        if std::mem::take(&mut self.frame_next) || self.plan.zoom == 0.0 {
            self.plan.frame(space, rect);
        }
        self.plan.navigate(ui, &response, false);
        let key = self.ground_key(outcome);
        let mut plan = std::mem::take(&mut self.plan);
        plan.ground(ui, &painter, rect, space, key, &self.square_colours(outcome));
        for (i, shape) in space.shapes.iter().enumerate() {
            if !self.view.hidden_shapes.contains(&shape.name) {
                plan.shape(&painter, rect, shape, colours::mix(colours::nth(i + 1), Color32::WHITE, 0.45), 1.5, true);
            }
        }
        let colouring = self.colouring(outcome);
        for (_, item) in self.visible(outcome) {
            let (look, colour) = colouring(item);
            plan.thing(&painter, rect, item, &look, colour, false);
        }
        if let Some((index, item)) = self.chosen_item(outcome) {
            let at = [item.position[0], item.position[2]];
            for other in outcome
                .placed
                .items
                .iter()
                .filter(|x| x.around == Some(index))
            {
                let to = [other.position[0], other.position[2]];
                painter.line_segment([plan.to_screen(rect, at), plan.to_screen(rect, to)], (1.0, Color32::from_white_alpha(140)));
            }
            plan.ring(&painter, rect, at, item.spacing, Color32::WHITE, "spacing");
            // a gathered thing keeps clear by its own piece, which its rule may have several of
            if let Some(rule) = outcome
                .file
                .find(ListKind::Rules, &item.rule)
                .filter(|_| item.around.is_none())
            {
                for (shape, clear) in outcome.file.resolved(rule).get("clear").amounts() {
                    plan.ring(&painter, rect, at, clear, colours::stop(Stop::Clearance), &shape);
                }
            }
            let (look, colour) = colouring(item);
            plan.thing(&painter, rect, item, &look, colour, true);
        }
        if let Some(square) = self.square.filter(|x| *x < space.squares()) {
            let [x, z] = space.centre(square);
            let h = space.square / 2.0;
            let marked = Rect::from_min_max(plan.to_screen(rect, [x - h, z - h]), plan.to_screen(rect, [x + h, z + h]));
            painter.rect_stroke(marked, 0.0, (2.0, Color32::WHITE), egui::StrokeKind::Outside);
        }
        self.plan = plan;
        if let Some(pointer) = response.hover_pos() {
            let at = self.plan.to_space(rect, pointer);
            if response.clicked() {
                self.click(at);
            }
            if let Some(square) = space
                .square_at(at)
                .filter(|_| !response.dragged() && !outcome.file.rules.is_empty())
            {
                let text = self.square_text(outcome, square);
                response.on_hover_text_at_pointer(text);
            }
        }
        rect
    }

    /// A square's value in every map, its tags and its height.
    pub fn square_text(&self, outcome: &Outcome, square: usize) -> String {
        let space = &outcome.space;
        let mut lines = vec![];
        let tags: Vec<&str> = space
            .tags
            .keys()
            .filter(|x| space.has_tag(square, x))
            .map(|x| x.as_str())
            .collect();
        if !space.is_open(square) {
            lines.push("not open".to_string());
        }
        if !tags.is_empty() {
            lines.push(format!("tags: {}", tags.join(", ")));
        }
        if let Some(height) = &space.height {
            lines.push(format!("height: {:.2}", height[square]));
        }
        for map in &outcome.file.maps {
            if let Some(values) = self.map_values(outcome, &map.id) {
                let stand_in = if self.is_missing(map) { " (stand-in)" } else { "" };
                lines.push(format!("{}: {:.2}{stand_in}", map.id, values.get(square).copied().unwrap_or(0.0)));
            }
        }
        let [x, z] = space.centre(square);
        lines.push(format!("at {x:.1}, {z:.1}"));
        lines.join("\n")
    }

    fn in_3d(&mut self, ui: &mut Ui, size: Vec2, outcome: &Outcome, asset: &mut Asset) -> Option<Rect> {
        let Some(viewer) = asset.view.as_deref_mut() else {
            ui.label("The 3D view needs the GPU, which the editor could not open");
            return None;
        };
        let space = &outcome.space;
        let ground = outcome.placed.items.len();
        let key = key_of((self.ground_key(outcome), &self.view.hidden_shapes));
        if self.scenery.0 != key {
            let mut meshes = space_meshes::ground(space, ground, &self.square_colours(outcome));
            for (i, shape) in space.shapes.iter().enumerate() {
                if !self.view.hidden_shapes.contains(&shape.name) {
                    meshes.push(space_meshes::shape(space, shape, ground, colours::mix(colours::nth(i + 1), Color32::WHITE, 0.45)));
                }
            }
            self.scenery = (key, meshes);
        }
        let shrink = space_meshes::shrink(space);
        let over = |at: [f32; 2]| [at[0], space.height_at(at), at[1]].map(|x| x * shrink);
        let mut meshes = self.scenery.1.clone();
        let colouring = self.colouring(outcome);
        let mut models = std::mem::take(&mut self.models);
        let mut left_out = 0;
        for (n, (index, item)) in self.visible(outcome).enumerate() {
            if n >= MOST_IN_3D {
                left_out += 1;
                continue;
            }
            let (look, colour) = colouring(item);
            let colour = if self.item == Some(item.seed) { Color32::WHITE } else { colour };
            meshes.push(space_meshes::thing(item, index, models.get(asset.project, &look.model), look.size, colour, shrink));
        }
        self.models = models;
        let mut options = ViewOptions::new(&asset.path.to_string_lossy());
        options.frame = std::mem::take(&mut self.frame_next);
        let shown = viewer.show(ui, size, &Drawing { meshes, moving: false }, &options);
        let rect = shown.response.rect;
        match shown.picked {
            Some(index) if index < ground => {
                let item = &outcome.placed.items[index];
                self.choose_item(item.seed, item.rule.clone());
            }
            Some(_) => {
                // the square whose middle is nearest to the pointer on the screen
                let pointer = shown.response.interact_pointer_pos().unwrap_or(Pos2::ZERO);
                self.item = None;
                self.square = (0..space.squares())
                    .filter_map(|i| (shown.to_screen)(over(space.centre(i))).map(|p| (i, p.distance(pointer))))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|x| x.0);
            }
            None => {}
        }
        if let Some(square) = self.square.filter(|x| *x < space.squares())
            && let Some(p) = (shown.to_screen)(over(space.centre(square)))
        {
            ui.painter_at(rect)
                .circle_stroke(p, 6.0, (2.0, Color32::WHITE));
        }
        if left_out > 0 {
            ui.painter_at(rect)
                .text(rect.left_top() + Vec2::splat(8.0), Align2::LEFT_TOP, format!("{left_out} more are not drawn in 3D"), FontId::proportional(12.0), colours::FIXED);
        }
        Some(rect)
    }

    /// What the colours of the squares mean, and what was clicked.
    fn key(&self, ui: &Ui, rect: Rect, outcome: &Outcome) {
        let painter = ui.painter_at(rect);
        let font = FontId::proportional(11.0);
        let text = ui.visuals().text_color();
        let mut at = rect.left_top() + Vec2::splat(8.0);
        if let Some(report) = self.why_report(outcome) {
            let stops: Vec<Stop> = Stop::ALL
                .into_iter()
                .filter(|x| report.squares.contains(x))
                .collect();
            let area = Rect::from_min_size(at - Vec2::splat(4.0), Vec2::new(150.0, stops.len() as f32 * 15.0 + 6.0));
            painter.rect_filled(area, 3.0, Color32::from_black_alpha(190));
            for stop in stops {
                painter.rect_filled(Rect::from_min_size(at + Vec2::new(0.0, 2.0), Vec2::splat(10.0)), 2.0, colours::stop(stop));
                painter.text(at + Vec2::new(16.0, 0.0), Align2::LEFT_TOP, stop.name(), font.clone(), text);
                at.y += 15.0;
            }
        } else if let Some(map) = &self.view.map {
            painter.rect_filled(Rect::from_min_size(at - Vec2::splat(4.0), Vec2::new(150.0, 34.0)), 3.0, Color32::from_black_alpha(190));
            painter.text(at, Align2::LEFT_TOP, format!("0   {map}   1"), font.clone(), text);
            for i in 0..28 {
                painter.rect_filled(Rect::from_min_size(at + Vec2::new(i as f32 * 5.0, 15.0), Vec2::new(5.0, 9.0)), 0.0, colours::heat(i as f32 / 27.0));
            }
        }
        if let (Some(square), Some(report)) = (self.square, self.chosen_rule().and_then(|x| outcome.placed.report(x))) {
            let galley = painter.layout(report.why(&outcome.space, square), FontId::proportional(13.0), text, rect.width() - 32.0);
            let at = rect.left_bottom() + Vec2::new(12.0, -12.0 - galley.size().y);
            painter.rect_filled(Rect::from_min_size(at, galley.size()).expand(6.0), 3.0, Color32::from_black_alpha(210));
            painter.galley(at, galley, text);
        }
    }
}
