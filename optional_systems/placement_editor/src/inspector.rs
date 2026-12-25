//! The right of the designer: whatever is chosen, its fields, and why things are where they are.
use crate::{Known, Outcome, PlacementEditor, Selection, colours, field_widgets, known};
use curio_editor_api::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Ui, Vec2};
use placement_core::{ListKind, NameKind, Owner, Piece, PlacementFile, RuleReport, StandIn, Stop};

impl PlacementEditor {
    pub(crate) fn inspector(&mut self, ui: &mut Ui, file: &mut PlacementFile) -> bool {
        let known = self.known(file);
        let mut changed = false;
        match self.selection.clone() {
            Selection::File => {
                ui.label(RichText::new("PLACEMENT").strong());
                ui.label("note")
                    .on_hover_text("The designer's notes. The editor rewrites the file, so YAML comments would be lost");
                changed |= ui
                    .add(egui::TextEdit::multiline(&mut file.note).desired_rows(4))
                    .changed();
                ui.label(
                    RichText::new("Choose a rule, map, area, gathered piece or thing on the left, or click a thing in the view.")
                        .small()
                        .weak(),
                );
            }
            Selection::Piece(kind, id) => {
                if kind == ListKind::Looks {
                    return self.look_fields(ui, file, &id, &known);
                }
                let Some(index) = file.list(kind).iter().position(|x| x.id == id) else {
                    ui.label("Nothing is chosen");
                    return false;
                };
                let before = file.list(kind)[index].clone();
                let mut piece = before.clone();
                ui.label(RichText::new(format!("{}   ({})", piece.title().to_uppercase(), piece.owner.word())).strong());
                ui.horizontal(|ui| {
                    ui.label("name");
                    if kind == ListKind::Rules {
                        ui.text_edit_singleline(&mut piece.name);
                    } else if let Some(x) = field_widgets::typed(ui, "piece_name", &id, 140.0) {
                        if file.rename(kind.names(), &id, &x) {
                            self.selection = Selection::Piece(kind, x.trim().to_string());
                            changed = true;
                        }
                    }
                });
                if changed {
                    return true;
                }
                match kind {
                    ListKind::Rules => {
                        ui.label(
                            RichText::new(format!("id {id}: its random choices come from this"))
                                .small()
                                .weak(),
                        );
                        ui.checkbox(&mut piece.on, "on");
                        self.why_panel(ui, &id);
                        let mut parent = before.clone();
                        parent.settings = file.inherited(&before);
                        field_widgets::fields(ui, &mut piece, Some(&parent), &known);
                    }
                    _ => {
                        let users = file.uses(kind.names(), &id);
                        let text = if users.is_empty() { "nothing uses it yet".to_string() } else { format!("used by {}", users.join(", ")) };
                        ui.label(RichText::new(text).small().weak());
                        if let Owner::Map(x) = piece.owner {
                            ui.label(RichText::new(x.help()).small().weak());
                            self.map_summary(ui, &id, &known);
                            if self.is_missing(&piece) {
                                changed |= stand_in(ui, file, &id);
                            }
                        }
                        field_widgets::fields(ui, &mut piece, None, &known);
                    }
                }
                if piece != before {
                    file.list_mut(kind)[index] = piece;
                    changed = true;
                }
            }
        }
        changed
    }

    fn look_fields(&mut self, ui: &mut Ui, file: &mut PlacementFile, id: &str, known: &Known) -> bool {
        ui.label(RichText::new(format!("{}   (thing)", id.to_uppercase())).strong());
        let mut renamed = None;
        ui.horizontal(|ui| {
            ui.label("name");
            renamed = field_widgets::typed(ui, "thing_name", id, 140.0);
        });
        if let Some(x) = renamed {
            if file.rename(NameKind::Thing, id, &x) {
                self.selection = Selection::Piece(ListKind::Looks, x.trim().to_string());
                return true;
            }
        }
        let users: Vec<String> = file.uses(NameKind::Thing, id).into_iter().collect();
        ui.label(
            RichText::new(format!("placed by {}", users.join(", ")))
                .small()
                .weak(),
        );
        ui.label(
            RichText::new("For the preview only: these never change the result")
                .small()
                .weak(),
        );
        let index = file.looks.iter().position(|x| x.id == id);
        let mut look = index.map_or(Piece::new(Owner::Look, id), |i| file.looks[i].clone());
        if !field_widgets::fields(ui, &mut look, None, known) {
            return false;
        }
        match index {
            Some(i) => file.looks[i] = look,
            None => file.looks.push(look),
        }
        // read again, as it may name another file now
        self.models.forget();
        true
    }

    /// How often the map has each value in the space, and a button that lays it over the view.
    fn map_summary(&mut self, ui: &mut Ui, id: &str, known: &Known) {
        let mut on = self.view.map.as_deref() == Some(id);
        if ui.checkbox(&mut on, "show over the space").changed() {
            self.view.map = on.then(|| id.to_string());
        }
        let Some(bars) = known.bars.get(id) else { return };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width().clamp(120.0, 260.0), 40.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
        let most = (bars.iter().copied().max().unwrap_or(1).max(1) as f32).sqrt();
        let step = rect.width() / known::BARS as f32;
        for (i, count) in bars.iter().enumerate() {
            let height = (*count as f32).sqrt() / most * (rect.height() - 4.0);
            let left = rect.left() + i as f32 * step;
            painter.rect_filled(Rect::from_min_max(Pos2::new(left, rect.bottom() - height), Pos2::new(left + step - 0.5, rect.bottom())), CornerRadius::ZERO, colours::heat((i as f32 + 0.5) / known::BARS as f32));
        }
        response.on_hover_text("How many open squares have each value, from 0 on the left to 1 on the right");
    }

    /// The count from all of a rule's spots down to those placed, and what the clicked thing or square has to say.
    fn why_panel(&mut self, ui: &mut Ui, rule: &str) {
        let Some(outcome) = self.outcome.clone() else { return };
        let Some(report) = outcome.placed.report(rule) else {
            ui.label(RichText::new("off: it places nothing").small().weak());
            return;
        };
        self.chosen_text(ui, &outcome, report);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            let along = report.squares.contains(&Stop::OffLine);
            ui.label(format!("{} {}", report.spots, if along { "spots along the line" } else { "open squares" }));
            for (stop, text) in [
                (Stop::Closed, "fell outside the open squares"),
                (Stop::Tags, "have the wrong tags"),
                (Stop::Area, "are in the wrong area"),
                (Stop::Needs, "do not meet its needs"),
                (Stop::Chance, "were not tried, by chance"),
                (Stop::Max, "came after it had placed its most"),
                (Stop::Clearance, "too close to a shape"),
                (Stop::Spacing, "too close to other things"),
                (Stop::Apart, "too close to its own"),
                (Stop::Placed, "placed"),
            ] {
                let count = report.count(stop);
                if count == 0 && stop != Stop::Placed {
                    continue;
                }
                ui.horizontal(|ui| {
                    let (swatch, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().rect_filled(swatch, 2.0, colours::stop(stop));
                    let on = self.view.only == Some(stop);
                    if ui
                        .selectable_label(on, format!("{count} {text}"))
                        .on_hover_text("Click to show only those squares")
                        .clicked()
                    {
                        self.view.only = (!on).then_some(stop);
                    }
                });
            }
            for (count, text) in [(report.grouped, "more to make up groups"), (report.gathered, "gathered round them")] {
                if count > 0 {
                    ui.label(RichText::new(format!("+ {count} {text}")).small().weak());
                }
            }
            if report.placed() == 0 {
                if let Some(stop) = report.main_reason() {
                    ui.label(RichText::new(format!("It placed nothing, mostly because of: {}", stop.name())).color(colours::WARNING));
                }
            }
        });
    }

    fn chosen_text(&self, ui: &mut Ui, outcome: &Outcome, report: &RuleReport) {
        if let Some((_, item)) = self
            .chosen_item(outcome)
            .filter(|x| x.1.rule == report.rule)
        {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(&item.thing).strong());
                for line in self.item_text(outcome, item) {
                    ui.label(RichText::new(line).small());
                }
            });
        } else if let Some(square) = self.square {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(RichText::new("The square you clicked").strong());
                ui.label(RichText::new(report.why(&outcome.space, square)).small());
            });
        }
    }

    /// Why a thing is where it is: its rule, its score, and what each like added or cost.
    pub fn item_text(&self, outcome: &Outcome, item: &placement_core::Item) -> Vec<String> {
        let mut lines = vec![];
        let title = outcome
            .file
            .find(ListKind::Rules, &item.rule)
            .map_or(item.rule.as_str(), |x| x.title());
        lines.push(format!("placed by {title}"));
        if let Some(round) = item.around.and_then(|x| outcome.placed.items.get(x)) {
            lines.push(format!("gathered round a {}, and has its score of {:.2}", round.thing, item.score));
        } else {
            lines.push(format!("score {:.2}", item.score));
            let likes = outcome
                .placed
                .report(&item.rule)
                .and_then(|x| Some(x.likes(x.square_of(&outcome.space, item)?)))
                .unwrap_or_default();
            if likes.is_empty() {
                lines.push("the rule likes nothing in particular, so every good square scores 1".to_string());
            }
            for x in likes {
                let cost = if x.factor >= 0.995 { "costs nothing".to_string() } else { format!("costs {:.0}%", (1.0 - x.factor) * 100.0) };
                lines.push(format!("{} is {:.2}, likes {:.2}: {cost}", x.map, x.value, x.like.at));
            }
        }
        lines.push(format!("scale {:.2}, turned {:.0}°, height {:.2}", item.scale, item.turn, item.position[1]));
        lines
    }
}

/// What the preview takes for a map the game would supply.
fn stand_in(ui: &mut Ui, file: &mut PlacementFile, id: &str) -> bool {
    let before = file.stand_ins.get(id).copied();
    let mut now = before;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.label(
            RichText::new("STAND-IN, for the preview only")
                .small()
                .color(colours::FIXED),
        )
        .on_hover_text("The game supplies this map, and this space does not have it. A game never uses the stand-in");
        ui.horizontal(|ui| {
            if ui.selectable_label(now.is_none(), "none").clicked() {
                now = None;
            }
            if ui
                .selectable_label(matches!(now, Some(StandIn::Value(_))), "one value")
                .clicked()
            {
                now = Some(StandIn::Value(0.5));
            }
            if ui
                .selectable_label(matches!(now, Some(StandIn::Noise(_))), "noise")
                .clicked()
            {
                now = Some(StandIn::Noise(8.0));
            }
        });
        match &mut now {
            Some(StandIn::Value(x)) => {
                ui.add(egui::Slider::new(x, 0.0..=1.0));
            }
            Some(StandIn::Noise(x)) => {
                ui.add(
                    egui::Slider::new(x, 0.5..=100.0)
                        .logarithmic(true)
                        .suffix(" units"),
                );
            }
            None => {
                ui.label(
                    RichText::new("It is 0 everywhere")
                        .small()
                        .color(Color32::GRAY),
                );
            }
        }
    });
    match now {
        Some(x) => file.stand_ins.insert(id.to_string(), x),
        None => file.stand_ins.remove(id),
    };
    now != before
}
