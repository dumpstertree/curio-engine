use crate::view::View;
use curio_editor_api::egui;
use curio_editor_api::{Asset, AssetEditor, DrawnMesh};
use piles_core::PileFile;
use piles_editor::{PieceAction, PileEditor};
use std::path::Path;

/// The pile designer with a file open in it, a frame at a time.
pub struct Desk {
    pub ctx: egui::Context,
    pub editor: PileEditor,
    pub text: String,
    pub view: View,
    pub time: f64,
}

impl Desk {
    pub fn new(text: &str) -> Desk {
        Desk {
            ctx: egui::Context::default(),
            editor: PileEditor::default(),
            text: text.to_string(),
            view: View::default(),
            time: 0.0,
        }
    }

    pub fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        self.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1500.0, 900.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let (editor, text, view) = (&mut self.editor, &mut self.text, &mut self.view);
        view.drawn.clear();
        let (path, project) = (Path::new("assets/a.pile"), Path::new("."));
        self.ctx.run(input, |ctx| {
            egui::SidePanel::right("inspector")
                .exact_width(300.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        editor.show_inspector(ui, &mut Asset { path, project, text, view: None });
                    });
                });
            egui::CentralPanel::default().show(ctx, |ui| {
                editor.show(ui, &mut Asset { path, project, text, view: Some(view) });
            });
        })
    }

    // the first frame of a file only frames the camera on it
    pub fn settle(&mut self) {
        for _ in 0..3 {
            self.frame(vec![]);
        }
    }

    pub fn act(&mut self, action: PieceAction) {
        let mut asset = Asset {
            path: Path::new("assets/a.pile"),
            project: Path::new("."),
            text: &mut self.text,
            view: None,
        };
        self.editor.act(&mut asset, action);
    }

    pub fn file(&self) -> PileFile {
        let (file, fixes) = PileFile::read(&self.text);
        assert!(fixes.is_empty(), "{fixes:?}");
        file
    }

    /// What the main view shows of the pile, leaving out the ground, figure and walls.
    pub fn pieces(&self) -> Vec<DrawnMesh> {
        let (drawing, _) = self
            .view
            .drawn
            .iter()
            .rev()
            .find(|(_, o)| !o.still)
            .unwrap();
        drawing
            .meshes
            .iter()
            .filter(|m| m.object < 1_000_000)
            .cloned()
            .collect()
    }

    pub fn triangles(&self) -> usize {
        self.pieces().iter().map(|m| m.mesh.indices.len() / 3).sum()
    }

    pub fn drag(&mut self, from: egui::Pos2, by: egui::Vec2) {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![egui::Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        for i in 1..=4 {
            self.frame(vec![egui::Event::PointerMoved(from + by * (i as f32 / 4.0))]);
        }
        self.frame(vec![button(from + by, false)]);
        self.frame(vec![]);
    }

    /// Every word on the screen.
    pub fn words(&mut self) -> String {
        fn collect(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(x) => out.push(x.galley.text().to_string()),
                egui::Shape::Vec(list) => list.iter().for_each(|x| collect(x, out)),
                _ => {}
            }
        }
        let mut out = vec![];
        for clipped in self.frame(vec![]).shapes {
            collect(&clipped.shape, &mut out);
        }
        out.join("\n")
    }
}
