//! Over the view: what is looked at, and how.
use crate::{PileEditor, StandOn, ViewMode, pile_editor::text_hash};
use curio_editor_api::egui::{self, Ui};

pub const LEVEL_NAMES: [&str; 6] = ["Full", "Reduced", "Far", "Level 4", "Level 5", "Level 6"];

impl PileEditor {
    pub(crate) fn toolbar(&mut self, ui: &mut Ui, levels: usize) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Frame")
                .on_hover_text("Frame the pile (F)")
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
            ui.label("On");
            egui::ComboBox::from_id_salt("pile_on")
                .selected_text(self.on.name())
                .show_ui(ui, |ui| {
                    for on in StandOn::ALL {
                        ui.selectable_value(&mut self.on, on, on.name());
                    }
                })
                .response
                .on_hover_text("What it lies on here. A game gives its own ground and walls");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Level");
            let name = |i: usize| LEVEL_NAMES.get(i).copied().unwrap_or("Level");
            let mut level = self.level.min(levels.saturating_sub(1));
            egui::ComboBox::from_id_salt("pile_level")
                .selected_text(if self.distance.is_some() { "by distance" } else { name(level) })
                .show_ui(ui, |ui| {
                    for i in 0..levels {
                        if ui
                            .selectable_label(level == i && self.distance.is_none(), name(i))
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
                .on_hover_text("Sees the pile from this far, at the level the game draws there")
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
            ui.label("View");
            egui::ComboBox::from_id_salt("pile_view")
                .selected_text(self.mode.name())
                .show_ui(ui, |ui| {
                    for mode in ViewMode::ALL {
                        ui.selectable_value(&mut self.mode, mode, mode.name());
                    }
                });
            ui.checkbox(&mut self.game_look, "Game look")
                .on_hover_text("Draws at the game's low resolution, where a pile that looks fine large may turn to noise");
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
        });
    }
}
