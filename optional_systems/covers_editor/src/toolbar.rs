//! Over the view: what is looked at, and how.
use crate::cover_editor::text_hash;
use crate::spaces::Spaces;
use crate::{CoverAction, CoverEditor, GrownView, Selection, ViewMode, lists_panel};
use covers_core::CoverFile;
use curio_editor_api::egui::{self, Ui};

impl CoverEditor {
    pub(crate) fn toolbar(&mut self, ui: &mut Ui, view: &GrownView, file: &CoverFile) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Frame")
                .on_hover_text("Stand at eye height and look across it (F)")
                .clicked()
            {
                self.frame_next = true;
            }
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
            ui.label("Space");
            let mut picked = None;
            egui::ComboBox::from_id_salt("cover_space")
                .selected_text(self.spaces.name.as_str())
                .show_ui(ui, |ui| {
                    for name in Spaces::names(&self.files.spaces) {
                        if ui
                            .selectable_label(self.spaces.name == name, name.as_str())
                            .clicked()
                        {
                            picked = Some(name);
                        }
                    }
                })
                .response
                .on_hover_text("The ground it is tried on: a sample, or a .space file of the project");
            if let Some(name) = picked {
                self.try_on(&name);
            }
            ui.separator();
            ui.label("View");
            egui::ComboBox::from_id_salt("cover_view")
                .selected_text(self.mode.name())
                .show_ui(ui, |ui| {
                    for mode in ViewMode::ALL {
                        ui.selectable_value(&mut self.mode, mode, mode.name());
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            if let Some(layer) = self.selection.layer().or(self.close_up) {
                let mut on = self.close_up.is_some();
                if ui
                    .checkbox(&mut on, "One up close")
                    .on_hover_text("Shows a single element of the chosen layer, with handles for its shape")
                    .changed()
                {
                    let mut file = file.clone();
                    lists_panel::apply(self, &mut file, CoverAction::CloseUp(on.then_some(layer)));
                }
            }
            if self.close_up.is_none() {
                self.distance(ui, view);
                let mut split = self.split.is_some();
                if ui
                    .checkbox(&mut split, "Split")
                    .on_hover_text("The same ground near and far: every element on the left, and what is drawn of it that far away on the right")
                    .changed()
                {
                    self.split = split.then_some(20.0);
                }
                if let Some(metres) = &mut self.split {
                    ui.add(egui::Slider::new(metres, 0.0..=view.cover.near_far.far).suffix(" m"));
                }
            }
            if matches!(self.selection, Selection::Field(_)) && self.close_up.is_none() {
                ui.checkbox(&mut self.over_field, "With the cover")
                    .on_hover_text("Shows the cover standing on the field's heat map");
            }
            ui.separator();
            ui.checkbox(&mut self.game_look, "Game look")
                .on_hover_text("Draws at the game's low resolution, where thin things may turn to noise");
            if self.game_look {
                ui.add(
                    egui::DragValue::new(&mut self.lines)
                        .range(60..=1080)
                        .suffix(" lines"),
                );
            }
            ui.checkbox(&mut self.figure, "Figure");
            ui.label("Sun");
            for x in &mut self.sun {
                ui.add(egui::DragValue::new(x).speed(0.02).range(-1.0..=1.0));
            }
            ui.color_edit_button_rgb(&mut self.light_colour)
                .on_hover_text("Light colour");
            ui.add(egui::Slider::new(&mut self.wind.strength, 0.0..=1.0).text("Wind"))
                .on_hover_text("How hard the wind blows in this view: a game has its own. 0 is still");
        });
    }

    // walks the camera back from what it looks at, at eye height
    fn distance(&mut self, ui: &mut Ui, view: &GrownView) {
        let (eye, target) = self.camera;
        let away = [eye[0] - target[0], eye[2] - target[2]];
        let far = away[0].hypot(away[1]).max(1e-3);
        let mut distance = far;
        ui.label("Distance");
        let slider = egui::Slider::new(&mut distance, 1.0..=(view.cover.near_far.far * 1.5).max(10.0))
            .logarithmic(true)
            .suffix(" m");
        if ui
            .add(slider)
            .on_hover_text("Walks back from what the camera looks at")
            .changed()
        {
            let to = [target[0] + away[0] / far * distance, target[2] + away[1] / far * distance];
            self.place = Some(([to[0], view.cover.ground_at(to) + 1.65, to[1]], target));
        }
    }
}
