//! The inspector: every field of what is chosen.
use crate::colours::heading;
use crate::field_widgets::field_row;
use crate::toolbar::LEVEL_NAMES;
use crate::{PileEditor, Selection};
use curio_editor_api::egui::{self, RichText, Ui};
use piles_core::{Level, Owner, PileFile, ShapeType, fields_of};

impl PileEditor {
    /// True when the file changed.
    pub(crate) fn inspector(&mut self, ui: &mut Ui, pile: &mut PileFile) -> bool {
        match self.selection {
            Selection::Pile(group) => {
                ui.label(heading(group.to_uppercase()));
                let mut changed = false;
                for field in fields_of(Owner::Pile).filter(|x| x.group == group && x.name != "format") {
                    changed |= field_row(ui, "pile", field, &mut pile.settings, field.default.setting(), &[]);
                }
                if group == "Detail levels" {
                    changed |= levels(ui, &mut pile.levels);
                }
                changed
            }
            Selection::Piece(i) => self.piece(ui, pile, i, None),
            Selection::Part(i, part) => self.piece(ui, pile, i, Some(part)),
        }
    }

    fn piece(&mut self, ui: &mut Ui, pile: &mut PileFile, index: usize, part: Option<usize>) -> bool {
        let whole = pile.clone();
        let of = whole.pieces.get(index);
        let piece = pile.pieces.get_mut(index);
        let piece = match part {
            Some(n) => piece.and_then(|x| x.parts.get_mut(n)),
            None => piece,
        };
        let (Some(piece), Some(of)) = (piece, of) else {
            ui.label("No piece chosen");
            return false;
        };
        let mut changed = false;
        ui.label(heading(format!("{}   ({})", piece.title().to_uppercase(), piece.shape.name())));
        ui.horizontal(|ui| {
            ui.label("name");
            changed |= ui.text_edit_singleline(&mut piece.name).changed();
        });
        ui.label(
            RichText::new(format!("id {}: its seeds are drawn from this", piece.id))
                .small()
                .weak(),
        );
        changed |= ui.checkbox(&mut piece.on, "on").changed();
        ui.horizontal(|ui| {
            ui.label("shape");
            egui::ComboBox::from_id_salt("pile_shape")
                .selected_text(piece.shape.name())
                .show_ui(ui, |ui| {
                    for shape in ShapeType::ALL
                        .into_iter()
                        .filter(|x| part.is_none() || x.is_simple())
                    {
                        if ui
                            .selectable_label(piece.shape == shape, shape.name())
                            .on_hover_text(shape.help())
                            .clicked()
                            && piece.shape != shape
                        {
                            piece.set_shape(shape);
                            changed = true;
                        }
                    }
                });
        });
        if piece.shape == ShapeType::Parts {
            ui.horizontal(|ui| {
                if self.opened.is_none() && ui.button("Open its parts").clicked() {
                    self.opened = Some(index);
                    self.frame_next = true;
                }
                ui.label(RichText::new(format!("{} parts", piece.parts.len())).weak());
            });
        }
        let owner = piece.owner();
        let mut groups: Vec<&str> = vec![];
        for field in fields_of(owner) {
            if !groups.contains(&field.group) {
                groups.push(field.group);
            }
        }
        for (i, group) in groups.into_iter().enumerate() {
            let fields: Vec<_> = fields_of(owner).filter(|x| x.group == group).collect();
            let used = fields.iter().any(|f| piece.settings.contains_key(f.name));
            egui::CollapsingHeader::new(heading(group))
                .id_salt(("pile_group", group))
                .default_open(used || i == 0)
                .show(ui, |ui| {
                    if group == "Colours" {
                        ui.label(
                            RichText::new(if part.is_some() { "What is not set here is its piece's" } else { "What is not set here is the pile's" })
                                .small()
                                .weak(),
                        );
                    }
                    for field in fields {
                        let unset = match group {
                            "Colours" if part.is_some() => whole.colour_setting(of, None, field.name),
                            "Colours" => whole.get(field.name),
                            _ => field.default.setting(),
                        };
                        changed |= field_row(ui, &piece.id, field, &mut piece.settings, unset, &self.models.names);
                    }
                });
        }
        changed
    }
}

fn levels(ui: &mut Ui, levels: &mut Vec<Level>) -> bool {
    let mut changed = false;
    let mut remove = None;
    egui::Grid::new("pile_levels").show(ui, |ui| {
        for title in ["", "from m", "keep", "detail", "shadows", ""] {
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
                    egui::DragValue::new(&mut level.keep)
                        .speed(0.01)
                        .range(0.0..=1.0),
                )
                .on_hover_text("Share of the pieces kept. The smallest go first, and the outline stays")
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut level.detail)
                        .speed(0.01)
                        .range(0.0..=1.0),
                )
                .on_hover_text("How finely each shape is cut, as a share of the full pile's")
                .changed();
            changed |= ui.checkbox(&mut level.casts_shadows, "").changed();
            if i > 0 && ui.small_button("×").clicked() {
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
            keep: last.keep * 0.5,
            detail: last.detail * 0.5,
            casts_shadows: last.casts_shadows,
        });
        changed = true;
    }
    if *levels != Level::defaults() && ui.small_button("↺ the usual three").clicked() {
        *levels = Level::defaults();
        changed = true;
    }
    changed
}
