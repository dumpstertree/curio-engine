//! The inspector: every field of what is chosen.
use crate::colours::heading;
use crate::field_widgets::field_row;
use crate::{CoverEditor, Selection};
use covers_core::{CoverFile, ElementType, Owner, PartFile, fields_of};
use curio_editor_api::egui::{self, RichText, Ui};

impl CoverEditor {
    /// True when the file changed.
    pub(crate) fn inspector(&mut self, ui: &mut Ui, file: &mut CoverFile) -> bool {
        // the maps of the file itself come and go with its text
        let mut known = self.known.clone();
        known
            .maps
            .extend(file.ground.maps.iter().map(|x| x.id.clone()));
        match self.selection {
            Selection::Cover(group) => {
                ui.label(heading(group.to_uppercase()));
                let mut changed = false;
                for field in fields_of(Owner::Cover).filter(|x| x.group == group && x.name != "format") {
                    changed |= field_row(ui, "cover", field, &mut file.settings, &known);
                }
                if group == "Ground" && !file.ground.maps.is_empty() {
                    ui.label(heading("MAPS").small());
                    for map in &file.ground.maps {
                        ui.label(format!("{}  ({})", map.id, map.owner.word()));
                    }
                    ui.label(
                        RichText::new("The cover's own maps, written as a .placement file has them")
                            .small()
                            .weak(),
                    );
                }
                changed
            }
            Selection::Field(i) => {
                let Some(pattern) = file.patterns.get_mut(i) else { return false };
                ui.label(heading(format!("{}   (field)", pattern.id.to_uppercase())));
                let mut changed = false;
                for field in fields_of(Owner::Pattern) {
                    changed |= field_row(ui, &pattern.id, field, &mut pattern.settings, &known);
                }
                let id = pattern.id.clone();
                ui.separator();
                let mut uses: Vec<String> = vec![];
                for layer in &file.layers {
                    for (name, by) in layer.follows() {
                        if by == id {
                            uses.push(format!("{}: {name}", layer.title()));
                        }
                    }
                }
                ui.label(
                    RichText::new(if uses.is_empty() {
                        "Nothing follows it yet: pick it under *follow* beside any number of a layer".to_string()
                    } else {
                        format!("Followed by {}", uses.join(", "))
                    })
                    .weak(),
                );
                changed
            }
            Selection::Layer(i) => match file.layers.get_mut(i) {
                Some(layer) => self.layer(ui, layer, &known),
                None => {
                    ui.label("No layer chosen");
                    false
                }
            },
        }
    }

    fn layer(&mut self, ui: &mut Ui, layer: &mut PartFile, known: &crate::known::Known) -> bool {
        let mut changed = false;
        let element = layer.element().unwrap_or(ElementType::Strand);
        ui.label(heading(format!("{}   ({})", layer.title().to_uppercase(), element.name())));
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
            ui.label("element");
            egui::ComboBox::from_id_salt("cover_element")
                .selected_text(element.name())
                .show_ui(ui, |ui| {
                    for x in ElementType::ALL {
                        if ui
                            .selectable_label(element == x, x.name())
                            .on_hover_text(x.help())
                            .clicked()
                            && element != x
                        {
                            layer.set_element(x);
                            changed = true;
                        }
                    }
                });
        });
        let owner = layer.owner;
        let mut groups: Vec<&str> = vec![];
        for field in fields_of(owner) {
            if !groups.contains(&field.group) {
                groups.push(field.group);
            }
        }
        for group in groups {
            let fields: Vec<_> = fields_of(owner).filter(|x| x.group == group).collect();
            let used = fields.iter().any(|f| layer.settings.contains_key(f.name));
            egui::CollapsingHeader::new(heading(group))
                .id_salt(("cover_group", group))
                .default_open(used || matches!(group, "How much" | "Shape"))
                .show(ui, |ui| {
                    for field in fields {
                        changed |= field_row(ui, &layer.id, field, &mut layer.settings, known);
                    }
                });
        }
        changed
    }
}
