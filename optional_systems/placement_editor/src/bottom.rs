//! Under the view: stepping through the rules, the seeds strip, and what was put right.
use crate::{Outcome, PlacementEditor, colours};
use curio_editor_api::egui::{self, Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};
use placement_core::{Fix, Space};

impl PlacementEditor {
    pub(crate) fn bottom(&mut self, ui: &mut Ui, fixes: &[Fix]) {
        let outcome = self.outcome.clone();
        ui.horizontal(|ui| {
            let Some(outcome) = &outcome else { return };
            self.steps(ui, outcome);
            ui.separator();
            let placed = &outcome.placed;
            ui.label(format!("{} placed in {:.1} ms", placed.items.len(), outcome.seconds * 1000.0));
        });
        if let Some(x) = &self.failed {
            ui.label(RichText::new(x).color(colours::WARNING));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Seeds").small().weak())
                .on_hover_text("Judge a design by its worst seed, not its best. Click one to look at it");
            for seed in self.seeds_shown() {
                ui.vertical(|ui| {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(116.0, 88.0), Sense::click());
                    ui.painter()
                        .rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
                    // the one looked at is the newest, also while the strip waits
                    let main = outcome.as_ref().filter(|x| x.seed == seed);
                    if let Some(x) = main.or(self.strip.iter().find(|x| x.seed == seed)) {
                        self.small_plan(ui, rect.shrink(3.0), x);
                    }
                    if seed == self.view.seed {
                        ui.painter()
                            .rect_stroke(rect, 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                    }
                    let named = ui.selectable_label(seed == self.view.seed, seed.to_string());
                    if response.clicked() || named.clicked() {
                        self.view.seed = seed;
                    }
                });
            }
        });
        let space = self
            .spaces
            .fixes()
            .iter()
            .map(|x| Fix::new(&format!("space/{}", x.at), x.what.clone()));
        let mut all: Vec<Fix> = fixes.iter().cloned().chain(space).collect();
        let put_right = all.len();
        if let Some(outcome) = &outcome {
            // what stands in for a map is no fault of the file
            all.extend(outcome.placed.fixes.iter().cloned());
        }
        if !all.is_empty() {
            let title = match (put_right, all.len() - put_right) {
                (n, 0) => format!("{n} things were put right"),
                (0, n) => format!("{n} things to look at"),
                (a, b) => format!("{a} things were put right, {b} to look at"),
            };
            egui::CollapsingHeader::new(RichText::new(title).color(colours::FIXED))
                .id_salt("placement_fixes")
                .show(ui, |ui| {
                    for fix in all {
                        ui.label(RichText::new(fix.to_string()).small());
                    }
                });
        }
    }

    fn steps(&mut self, ui: &mut Ui, outcome: &Outcome) {
        let count = outcome.placed.reports.len();
        ui.label("Step")
            .on_hover_text("Runs the rules up to one of them, and shows the space and its traces as that rule found them");
        if count == 0 {
            ui.label(RichText::new("no rules").weak());
            return;
        }
        let last = count - 1;
        let now = self.view.step.map(|x| x.min(last));
        let at = now.unwrap_or(last);
        let mut to = now;
        if ui.small_button("|<").clicked() {
            to = Some(0);
        }
        if ui.small_button("<").clicked() {
            to = Some(at.saturating_sub(1));
        }
        let title = outcome
            .placed
            .reports
            .get(at)
            .and_then(|x| outcome.file.rules.iter().find(|r| r.id == x.rule))
            .map(|x| x.title().to_string())
            .unwrap_or_default();
        ui.label(format!("{} of {count}", at + 1))
            .on_hover_text(&title);
        if ui.small_button(">").clicked() {
            to = Some((at + 1).min(last));
        }
        if ui
            .small_button(">|")
            .on_hover_text("All the rules")
            .clicked()
        {
            to = None;
        }
        if now.is_some() {
            ui.label(RichText::new(format!("as {title} found it")).small().weak());
        }
        if to != now {
            // follows the step, so its counts and its maps are what the inspector shows
            if let Some(report) = to.and_then(|x| outcome.placed.reports.get(x)) {
                self.selection = crate::Selection::Piece(placement_core::ListKind::Rules, report.rule.clone());
            }
        }
        self.view.step = to;
    }

    fn small_plan(&self, ui: &Ui, rect: Rect, outcome: &Outcome) {
        let space: &Space = &outcome.space;
        let [w, d] = space.size();
        if w <= 0.0 || d <= 0.0 {
            return;
        }
        let zoom = (rect.width() / w).min(rect.height() / d);
        let painter = ui.painter_at(rect);
        let corner = rect.center() - Vec2::new(w, d) * zoom / 2.0;
        painter.rect_filled(Rect::from_min_size(corner, Vec2::new(w, d) * zoom), 0.0, Color32::from_gray(50));
        // closed squares, a run of them at a time and no finer than the picture shows
        let step = ((1.0 / (zoom * space.square)).ceil() as usize).max(1);
        let side = space.square * zoom;
        for v in (0..space.depth).step_by(step) {
            let mut from = None;
            for u in (0..=space.width).step_by(step) {
                let closed = u < space.width && !space.is_open(v * space.width + u);
                match (closed, from) {
                    (true, None) => from = Some(u),
                    (false, Some(x)) => {
                        let low = corner + Vec2::new(x as f32, v as f32) * side;
                        let size = Vec2::new((u - x) as f32, step as f32) * side + Vec2::splat(0.5);
                        painter.rect_filled(Rect::from_min_size(low, size), 0.0, Color32::from_gray(20));
                        from = None;
                    }
                    _ => {}
                }
            }
        }
        let colouring = self.colouring(outcome);
        for item in &outcome.placed.items {
            let (look, colour) = colouring(item);
            let at: Pos2 = corner + Vec2::new(item.position[0] - space.origin[0], item.position[2] - space.origin[1]) * zoom;
            let size = (look.size * item.scale * zoom).max(1.5);
            painter.rect_filled(Rect::from_center_size(at, Vec2::splat(size)), size * 0.3, colour);
        }
    }
}
