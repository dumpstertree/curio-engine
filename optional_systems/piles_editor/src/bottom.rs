//! Under the view: building it a piece at a time, the seeds strip, and what it costs.
use crate::colours::{FIXED, WARNING};
use crate::toolbar::LEVEL_NAMES;
use crate::{BuiltView, PileEditor};
use curio_editor_api::egui::{self, RichText, Ui, Vec2};
use curio_editor_api::{Asset, Drawing, ViewOptions};
use piles_core::{Fix, PileFile, Setting};

const STRIP: usize = 6;

impl PileEditor {
    pub(crate) fn steps(&mut self, ui: &mut Ui, pile: &PileFile, view: &BuiltView) {
        let built = &view.built;
        let all = built.placed.len();
        let mut at = self.step.map_or(all, |x| x.min(all));
        ui.horizontal(|ui| {
            ui.label("Step")
                .on_hover_text("Builds it a piece at a time, in the order they are put down");
            if ui.small_button("|<").clicked() {
                at = 0;
            }
            if ui.small_button("<").clicked() {
                at = at.saturating_sub(1);
            }
            ui.label(format!("{at} of {all}"));
            if ui.small_button(">").clicked() {
                at = (at + 1).min(all);
            }
            if ui.small_button(">|").clicked() {
                at = all;
            }
            if all > 1 {
                ui.add(egui::Slider::new(&mut at, 0..=all).show_value(false));
            }
            ui.separator();
            let budget = pile.number("max_triangles") as usize;
            let triangles = built.levels.first().map_or(0, |x| x.mesh.triangles());
            let text = RichText::new(format!("{triangles} / {budget} triangles"));
            ui.label(if triangles > budget { text.color(WARNING) } else { text });
            if at > 0 && at < all {
                ui.label(RichText::new(built.placed[at - 1].id.as_str()).weak());
            }
        });
        self.step = (at < all).then_some(at);
    }

    pub(crate) fn readouts(&self, ui: &mut Ui, pile: &PileFile, view: &BuiltView, fixes: &[Fix]) {
        let built = &view.built;
        egui::Grid::new("pile_readouts")
            .striped(true)
            .show(ui, |ui| {
                for title in ["level", "from", "triangles", "pieces"] {
                    ui.label(RichText::new(title).small().weak());
                }
                ui.end_row();
                for (i, level) in built.levels.iter().enumerate() {
                    ui.label(LEVEL_NAMES.get(i).copied().unwrap_or(""));
                    ui.label(format!("{} m", level.from));
                    ui.label(level.mesh.triangles().to_string());
                    ui.label(level.pieces.to_string());
                    ui.end_row();
                }
            });
        let lost: usize = built.left_out.iter().map(|x| x.count).sum();
        ui.label(format!("built in {:.1} ms · {:.2} m wide · {:.2} m tall · {} placed · {lost} left out", built.seconds * 1000.0, built.width(), built.height(), built.placed.len()));
        for x in &built.left_out {
            ui.label(RichText::new(format!("{} {} left out: {}", x.count, x.piece, x.why.text())).color(WARNING));
        }
        let shaky = built.placed.iter().filter(|x| x.is_shaky()).count();
        if shaky > 0 {
            ui.label(RichText::new(format!("{shaky} touch very little: see them in What holds what")).color(FIXED));
        }
        let budget = pile.number("max_triangles") as usize;
        if let Some(full) = built.levels.first().filter(|x| x.mesh.triangles() > budget) {
            let costliest = full
                .piece_triangles
                .iter()
                .enumerate()
                .max_by_key(|x| x.1)
                .and_then(|(i, n)| Some((pile.pieces.get(i)?.title(), n)));
            if let Some((piece, n)) = costliest {
                ui.label(RichText::new(format!("{} triangles is over the budget of {budget}; {piece} costs the most ({n})", full.mesh.triangles())).color(WARNING));
            }
        }
        let all: Vec<&Fix> = fixes.iter().chain(&built.fixes).collect();
        if !all.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("{} things were put right", all.len())).color(FIXED))
                .id_salt("pile_fixes")
                .show(ui, |ui| {
                    for fix in all {
                        ui.label(RichText::new(fix.to_string()).small());
                    }
                });
        }
    }

    pub(crate) fn strip(&mut self, ui: &mut Ui, asset: &mut Asset, pile: &mut PileFile, text: u64, dragging: bool) -> bool {
        let mut changed = false;
        if !dragging {
            self.strip_text = text;
        }
        let approved: Vec<u64> = match pile.get("seeds") {
            Setting::Numbers(x) => x.iter().map(|x| *x as u64).collect(),
            _ => vec![],
        };
        let mut seeds = approved.clone();
        let mut next = self.seed;
        while seeds.len() < STRIP {
            if !seeds.contains(&next) {
                seeds.push(next);
            }
            next += 1;
        }
        seeds.truncate(12);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Seeds").small().weak())
                .on_hover_text("Judge a design by its worst pile, not its best. Star the good ones to approve them");
            let strip_text = self.strip_text;
            for (i, seed) in seeds.iter().enumerate() {
                ui.vertical(|ui| {
                    let size = Vec2::splat(92.0);
                    if strip_text == text || self.cache.has(self.key(strip_text, *seed, true)) {
                        let view = self.built(pile, strip_text, *seed, true);
                        let drawing = Drawing { meshes: view.whole(), moving: false };
                        let mut options = ViewOptions::new(&format!("{}#strip{i}", asset.path.display()));
                        options.still = true;
                        options.frame = self.frame_strip;
                        options.light = Some((self.sun, self.light_colour));
                        if let Some(viewer) = asset.view.as_deref_mut()
                            && viewer.show(ui, size, &drawing, &options).response.clicked()
                        {
                            self.seed = *seed;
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
                            pile.settings
                                .insert("seeds".to_string(), Setting::Numbers(list));
                            changed = true;
                        }
                    });
                });
            }
        });
        self.frame_strip = false;
        changed
    }
}
