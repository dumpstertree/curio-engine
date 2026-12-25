//! Under the view: what it costs, the seeds strip, and what was put right.
use crate::centre::Tiles;
use crate::colours::{FIXED, WARNING};
use crate::ground_look::GroundLook;
use crate::tile_view::TileView;
use crate::{CoverEditor, GrownView};
use covers_core::{Cost, CoverFile, Fix, Setting};
use curio_editor_api::egui::{self, RichText, Ui, Vec2};
use curio_editor_api::{Asset, Drawing, ViewOptions};
use std::rc::Rc;

const STRIP: usize = 6;

/// As in `41,000`.
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl CoverEditor {
    /// One line, always in view.
    pub(crate) fn cost(&self, ui: &mut Ui, view: &GrownView, tiles: &Tiles, built: &[Rc<TileView>], cut: bool) {
        let mut all = Cost::default();
        built.iter().flat_map(|x| &x.costs).for_each(|x| all += *x);
        let steps = view.cover.near_far.steps.len();
        let (mut near, mut middle, mut far) = (0, 0, 0);
        for (_, step) in tiles {
            match *step {
                0 => near += 1,
                x if x < steps / 2 => middle += 1,
                _ => far += 1,
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} elements drawn of {}", grouped(all.elements), grouped(view.count())));
            ui.separator();
            ui.label(format!("{} triangles", grouped(all.triangles)));
            ui.separator();
            ui.label(format!("{:.1} ms", view.seconds.get() * 1000.0))
                .on_hover_text("How long the tiles that last came near took to build");
            ui.separator();
            ui.label(format!("{near} near, {middle} middle, {far} far tiles"));
            if cut {
                ui.label(RichText::new("too much to show at once: only the nearest is").color(WARNING));
            }
        });
    }

    pub(crate) fn readouts(&self, ui: &mut Ui, file: &CoverFile, tiles: &Tiles, built: &[Rc<TileView>], own: &[Fix], fixes: &[Fix]) {
        let mut costs = vec![Cost::default(); file.layers.len()];
        for x in built {
            costs
                .iter_mut()
                .zip(&x.costs)
                .for_each(|(sum, x)| *sum += *x);
        }
        let all: Vec<&Fix> = fixes.iter().chain(own).collect();
        // what a square metre comes to close by, where it is thickest
        let close = tiles
            .iter()
            .zip(built)
            .filter(|x| x.0.1 == 0)
            .map(|x| &x.1.costs)
            .max_by_key(|x| x.iter().map(|x| x.triangles).sum::<usize>())
            .cloned()
            .unwrap_or_default();
        egui::Grid::new("cover_costs").striped(true).show(ui, |ui| {
            for title in ["layer", "elements", "triangles", "to a m² close by"] {
                ui.label(RichText::new(title).small().weak());
            }
            ui.end_row();
            for (i, layer) in file.layers.iter().enumerate() {
                let cost = costs.get(i).copied().unwrap_or_default();
                ui.label(layer.title());
                ui.label(grouped(cost.elements));
                ui.label(grouped(cost.triangles));
                ui.label(grouped(close.get(i).map_or(0, |x| x.triangles) / 16));
                ui.end_row();
            }
        });
        let budget = file.number("max_triangles") as usize;
        let own = close.iter().map(|x| x.triangles).sum::<usize>() / 16;
        if own > budget
            && let Some((i, most)) = close.iter().enumerate().max_by_key(|x| x.1.triangles)
        {
            let name = file.layers.get(i).map_or("", |x| x.title());
            ui.label(RichText::new(format!("{} triangles to a square metre is over the budget of {}; {name} costs the most ({})", grouped(own), grouped(budget), grouped(most.triangles / 16))).color(WARNING));
        }
        if !all.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("{} things were put right", all.len())).color(FIXED))
                .id_salt("cover_fixes")
                .show(ui, |ui| {
                    for fix in all {
                        ui.label(RichText::new(fix.to_string()).small());
                    }
                });
        }
    }

    pub(crate) fn strip(&mut self, ui: &mut Ui, asset: &mut Asset, file: &mut CoverFile, view: &GrownView, text: u64, dragging: bool) -> bool {
        let mut changed = false;
        if !dragging {
            self.strip_text = text;
        }
        let approved: Vec<u64> = match file.get("seeds") {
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
        seeds.truncate(8);
        // the same few tiles for each, seen from over them
        let target = self.camera.1;
        let from = [target[0] - 3.2, target[2] - 3.2];
        // over a slope too
        let up = (target[1] + 2.6).max(view.cover.ground_at(from) + 1.8);
        let look = ([from[0], up, from[1]], target);
        // one new one a frame, so a change does not stop the editor for all of them
        let mut grew = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Seeds").small().weak())
                .on_hover_text("Judge a design by its worst ground, not its best. Star the good ones to approve them");
            for (i, seed) in seeds.iter().enumerate() {
                ui.vertical(|ui| {
                    let size = Vec2::splat(92.0);
                    let kept = self.cache.has(self.key(self.strip_text, *seed));
                    if kept || (self.strip_text == text && !grew) {
                        grew |= !kept;
                        let view = self.grown(file, self.strip_text, *seed);
                        let mut tiles = view.cover.in_reach(look.0);
                        tiles.retain(|x| view.cover.distance(x.0, target) < 1.5);
                        tiles.iter_mut().for_each(|x| x.1 = 0);
                        let mut meshes = view.meshes(&tiles, None, |_, _| None);
                        meshes.extend(view.ground(GroundLook::Stained));
                        let mut options = ViewOptions::new(&format!("{}#strip{i}", asset.path.display()));
                        options.still = true;
                        options.look = Some(look);
                        options.light = Some((self.sun, self.light_colour));
                        if let Some(viewer) = asset.view.as_deref_mut()
                            && viewer
                                .show(ui, size, &Drawing { meshes, moving: false }, &options)
                                .response
                                .clicked()
                        {
                            self.seed = *seed;
                        }
                    } else {
                        ui.allocate_exact_size(size, egui::Sense::hover());
                        ui.ctx().request_repaint();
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
                            file.settings
                                .insert("seeds".to_string(), Setting::Numbers(list));
                            changed = true;
                        }
                    });
                });
            }
        });
        changed
    }
}
