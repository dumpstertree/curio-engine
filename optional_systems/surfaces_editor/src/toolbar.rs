//! Over the view: how old it is, where it is seen, and how.
use crate::{StandOn, SurfaceEditor, TRY_PLACES, ViewMode};
use curio_editor_api::egui::{self, RichText, Ui};
use surfaces_core::{Setting, SurfaceFile};

impl SurfaceEditor {
    /// True when the file changed.
    pub(crate) fn toolbar(&mut self, ui: &mut Ui, file: &mut SurfaceFile) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Frame")
                .on_hover_text("Stand at eye height and look at the corner (F)")
                .clicked()
            {
                self.frame_next = true;
            }
            ui.separator();
            ui.label("Age");
            let mut age = file.number("age");
            let slider = egui::Slider::new(&mut age, 0.0..=1.0).fixed_decimals(2);
            if ui
                .add(slider)
                .on_hover_text("From newly laid to a ruin. A game can give each place its own")
                .changed()
            {
                file.settings
                    .insert("age".to_string(), Setting::Number(age));
                changed = true;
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
            let mut seeds: Vec<f32> = match file.get("seeds") {
                Setting::Numbers(x) => x,
                _ => vec![],
            };
            let starred = seeds.iter().any(|x| *x as u64 == self.seed);
            if ui
                .small_button(if starred { "★" } else { "☆" })
                .on_hover_text("Approve this seed")
                .clicked()
            {
                if starred {
                    seeds.retain(|x| *x as u64 != self.seed);
                } else {
                    seeds.push(self.seed as f32);
                }
                file.settings
                    .insert("seeds".to_string(), Setting::Numbers(seeds));
                changed = true;
            }
            ui.separator();
            ui.label("Place");
            let mut place = self.place_name.clone();
            let mut on = self.on.clone();
            egui::ComboBox::from_id_salt("surface_place")
                .selected_text(place.as_str())
                .show_ui(ui, |ui| {
                    for name in TRY_PLACES
                        .iter()
                        .copied()
                        .chain(self.files.spaces.iter().map(String::as_str))
                    {
                        ui.selectable_value(&mut place, name.to_string(), name);
                    }
                })
                .response
                .on_hover_text("Where it is tried: a sample, or a .space file of the project");
            ui.label("On");
            egui::ComboBox::from_id_salt("surface_on")
                .selected_text(on.name().to_string())
                .show_ui(ui, |ui| {
                    for x in StandOn::PLAIN {
                        ui.selectable_value(&mut on, x.clone(), x.name());
                    }
                    for x in &self.files.models {
                        ui.selectable_value(&mut on, StandOn::Mesh(x.clone()), x);
                    }
                })
                .response
                .on_hover_text("Part of the place, or a wall's own .glb that looks along +z, which the layers alone lie over");
            if place != self.place_name || on != self.on {
                self.try_on(&place, on);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("View");
            egui::ComboBox::from_id_salt("surface_view")
                .selected_text(self.mode.name())
                .show_ui(ui, |ui| {
                    for mode in ViewMode::ALL {
                        ui.selectable_value(&mut self.mode, mode, mode.name());
                    }
                });
            ui.label("Map");
            egui::ComboBox::from_id_salt("surface_map")
                .selected_text(if self.map.is_empty() { "none" } else { self.map.as_str() })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.map, String::new(), "none");
                    let mut names = self.known.maps.clone();
                    names.extend(file.ground.maps.iter().map(|x| x.id.clone()));
                    names.extend(["paved", "broken"].map(str::to_string));
                    names.extend(
                        file.layers
                            .iter()
                            .map(|x| x.text("leaves"))
                            .filter(|x| !x.is_empty()),
                    );
                    for name in names {
                        ui.selectable_value(&mut self.map, name.clone(), name);
                    }
                })
                .response
                .on_hover_text("Lays a map over the view, dark where it is 0 and pale where it is 1");
            let mut wide = self.wide;
            if ui
                .checkbox(&mut wide, "Repeat check")
                .on_hover_text("A floor 48 metres wide from high up, where a repeat or a seam would be plain")
                .changed()
            {
                self.check_repeats(wide);
            }
            ui.separator();
            ui.add(
                egui::DragValue::new(&mut self.texels)
                    .range(2.0..=64.0)
                    .suffix(" texels/m"),
            )
            .on_hover_text("How fine its pictures are. The size of a texel is the game's to set, and is not in the file");
            ui.checkbox(&mut self.game_look, "Game look")
                .on_hover_text("Draws at the game's low resolution");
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
            if self.alone.is_some() {
                ui.label(RichText::new("one layer alone").color(crate::colours::MARKED));
            }
        });
        changed
    }
}
