//! The inspector: every field of what is chosen.
use crate::colours::heading;
use crate::field_widgets::field_row;
use crate::{Selection, SurfaceEditor};
use curio_editor_api::egui::{self, RichText, Ui};
use std::collections::BTreeMap;
use surfaces_core::{Field, LayerType, Owner, PartFile, Setting, SurfaceFile, fields_of};

impl SurfaceEditor {
    /// True when the file changed.
    pub(crate) fn inspector(&mut self, ui: &mut Ui, file: &mut SurfaceFile, now: f64) -> bool {
        match self.selection {
            Selection::Surface => {
                ui.label(heading("SURFACE"));
                let fields: Vec<_> = fields_of(Owner::Surface)
                    .filter(|x| x.name != "format")
                    .collect();
                let changed = self.rows(ui, "surface", &fields, &mut file.settings, now);
                if !file.ground.maps.is_empty() {
                    ui.label(heading("MAPS").small());
                    for map in &file.ground.maps {
                        ui.label(format!("{}  ({})", map.id, map.owner.word()));
                    }
                    ui.label(
                        RichText::new("The surface's own maps, written as a .placement file has them")
                            .small()
                            .weak(),
                    );
                }
                changed
            }
            Selection::Base => {
                ui.label(heading("BASE"));
                ui.label(
                    RichText::new("What is under the pattern, and shows where pieces are gone")
                        .small()
                        .weak(),
                );
                self.folds(ui, &mut file.base, now)
            }
            Selection::Pattern => {
                ui.label(heading(format!("PATTERN   ({})", file.pattern.text("kind"))));
                self.folds(ui, &mut file.pattern, now)
            }
            Selection::Layer(i) => {
                let own: Vec<String> = file.ground.maps.iter().map(|x| x.id.clone()).collect();
                self.known.maps.extend(own.iter().cloned());
                let changed = match file.layers.get_mut(i) {
                    Some(layer) => self.layer(ui, layer, now),
                    None => false,
                };
                // the file's own maps come and go with its text
                self.known.maps.truncate(self.known.maps.len() - own.len());
                changed
            }
        }
    }

    fn layer(&mut self, ui: &mut Ui, layer: &mut PartFile, now: f64) -> bool {
        let mut changed = false;
        let kind = layer.kind().unwrap_or(LayerType::Stain);
        ui.label(heading(format!("{}   ({})", layer.title().to_uppercase(), kind.name())));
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
        ui.horizontal(|ui| {
            ui.label("type");
            egui::ComboBox::from_id_salt("surface_type")
                .selected_text(kind.name())
                .show_ui(ui, |ui| {
                    for x in LayerType::ALL {
                        if ui
                            .selectable_label(kind == x, x.name())
                            .on_hover_text(x.help())
                            .clicked()
                            && kind != x
                        {
                            layer.set_kind(x);
                            changed = true;
                        }
                    }
                });
        });
        changed | self.folds(ui, layer, now)
    }

    // a part's fields in their groups
    fn folds(&mut self, ui: &mut Ui, part: &mut PartFile, now: f64) -> bool {
        let mut changed = false;
        let mut groups: Vec<&str> = vec![];
        for field in fields_of(part.owner) {
            if !groups.contains(&field.group) {
                groups.push(field.group);
            }
        }
        for group in groups {
            let fields: Vec<_> = fields_of(part.owner).filter(|x| x.group == group).collect();
            egui::CollapsingHeader::new(heading(group))
                .id_salt(("surface_group", group))
                .default_open(true)
                .show(ui, |ui| {
                    changed |= self.rows(ui, &part.id, &fields, &mut part.settings, now);
                });
        }
        changed
    }

    fn rows(&mut self, ui: &mut Ui, id: &str, fields: &[&'static Field], settings: &mut BTreeMap<String, Setting>, now: f64) -> bool {
        let mut changed = false;
        for field in fields {
            let mut follows = None;
            changed |= field_row(ui, id, field, settings, &self.known, &mut follows);
            // lights up in the view for as long as the menu is open
            if let Some(x) = follows {
                self.follows = Some((x, now));
                ui.ctx().request_repaint();
            }
        }
        changed
    }
}
