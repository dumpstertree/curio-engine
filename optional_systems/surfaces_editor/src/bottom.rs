//! Under the view: what it costs, the same surface at five ages, and what was put right.
use crate::SurfaceEditor;
use crate::colours::FIXED;
use crate::laid_view::LaidView;
use crate::scenery;
use curio_editor_api::egui::{self, RichText, Ui, Vec2};
use curio_editor_api::{Asset, Drawing, ViewOptions};
use surfaces_core::{Fix, Look, Setting, SurfaceFile};

const AGES: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
// texels to a metre of a small view
const COARSE: f32 = 12.0;

impl SurfaceEditor {
    /// One line, always in view.
    pub(crate) fn cost(&self, ui: &mut Ui, view: &LaidView) {
        let (pictures, side, texels, triangles, seconds) = view.cost();
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{pictures} {}", if pictures == 1 { "picture" } else { "pictures" }));
            ui.separator();
            ui.label(format!("{side} px"))
                .on_hover_text("The longest side of a picture");
            ui.separator();
            ui.label(format!("{:.1} MB", texels as f32 * 4.0 / 1e6))
                .on_hover_text("What the pictures take on the graphics card");
            ui.separator();
            ui.label(format!("{triangles} triangles"));
            ui.separator();
            ui.label(format!("{:.1} ms", seconds * 1000.0))
                .on_hover_text("How long it took to make");
        });
    }

    pub(crate) fn put_right(&self, ui: &mut Ui, view: &LaidView, fixes: &[Fix]) {
        let all: Vec<&Fix> = fixes.iter().chain(&view.surface.fixes).collect();
        if all.is_empty() {
            ui.label(RichText::new("Nothing had to be put right").small().weak());
            return;
        }
        egui::CollapsingHeader::new(RichText::new(format!("{} things were put right", all.len())).color(FIXED))
            .id_salt("surface_fixes")
            .show(ui, |ui| {
                for fix in all {
                    ui.label(RichText::new(fix.to_string()).small());
                }
            });
    }

    /// The same surface from newly laid to a ruin. True when one was chosen.
    pub(crate) fn ages(&mut self, ui: &mut Ui, asset: &mut Asset, file: &mut SurfaceFile, text: u64, dragging: bool) -> bool {
        let mut changed = false;
        if !dragging {
            self.strip_text = text;
        }
        let now = file.number("age");
        // one new one a frame, so a change does not stop the editor for all of them
        let mut made = false;
        for (i, age) in AGES.into_iter().enumerate() {
            ui.vertical(|ui| {
                let size = Vec2::new(116.0, 92.0);
                let kept = self
                    .cache
                    .has(self.key(self.strip_text, self.seed, Some(age), COARSE));
                let mut picked = false;
                if kept || (self.strip_text == text && !made) {
                    made |= !kept;
                    let view = self.laid(file, self.strip_text, Some(age), COARSE);
                    let meshes = view
                        .sheets(Look::Real)
                        .iter()
                        .map(|x| scenery::drawn(0, x.mesh.clone(), [0.0; 3], [1.0; 3], Some(x.picture.clone()), true))
                        .collect();
                    let mut options = ViewOptions::new(&format!("{}#age{i}", asset.path.display()));
                    options.still = true;
                    options.look = Some(self.first_look(view.surface.place(), &self.on));
                    options.light = Some((self.sun, self.light_colour));
                    if let Some(viewer) = asset.view.as_deref_mut() {
                        picked |= viewer
                            .show(ui, size, &Drawing { meshes, moving: false }, &options)
                            .response
                            .clicked();
                    }
                } else {
                    ui.allocate_exact_size(size, egui::Sense::hover());
                    ui.ctx().request_repaint();
                }
                let name = match i {
                    0 => "new".to_string(),
                    4 => "ruin".to_string(),
                    _ => format!("{age}"),
                };
                picked |= ui
                    .selectable_label((now - age).abs() < 0.005, name)
                    .clicked();
                if picked {
                    file.settings
                        .insert("age".to_string(), Setting::Number(age));
                    changed = true;
                }
            });
        }
        changed
    }
}
