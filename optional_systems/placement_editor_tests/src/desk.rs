use crate::view::View;
use curio_editor_api::egui;
use curio_editor_api::{Asset, AssetEditor};
use placement_core::{PlacementFile, Setting};
use placement_editor::{ListAction, PlacementEditor};
use std::path::Path;
use std::time::{Duration, Instant};

/// The placement designer with a file open in it, a frame at a time.
pub struct Desk {
    pub ctx: egui::Context,
    pub editor: PlacementEditor,
    pub text: String,
    pub view: View,
    pub time: f64,
    pub tick: f64,
    pub lowest: f32,
}

impl Desk {
    pub fn new(text: &str) -> Desk {
        Desk {
            ctx: egui::Context::default(),
            editor: PlacementEditor::default(),
            text: text.to_string(),
            view: View::default(),
            time: 0.0,
            tick: 1.0,
            lowest: 0.0,
        }
    }

    pub fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        self.time += self.tick;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1500.0, 900.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let (editor, text, view) = (&mut self.editor, &mut self.text, &mut self.view);
        let mut lowest = 0.0;
        let output = self.ctx.run(input, |ctx| {
            egui::SidePanel::right("inspector")
                .exact_width(300.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let mut asset = Asset {
                            path: Path::new("assets/woods.placement"),
                            project: Path::new("."),
                            text,
                            view: None,
                        };
                        editor.show_inspector(ui, &mut asset);
                    });
                });
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut asset = Asset {
                    path: Path::new("assets/woods.placement"),
                    project: Path::new("."),
                    text,
                    view: Some(view),
                };
                editor.show(ui, &mut asset);
                lowest = ui.min_rect().bottom();
            });
        });
        self.lowest = lowest;
        output
    }

    // draws until the space is filled for the file as it stands
    pub fn settle(&mut self) {
        let start = Instant::now();
        self.frame(vec![]);
        while self.editor.is_working() {
            assert!(start.elapsed() < Duration::from_secs(30), "the space was never filled");
            std::thread::sleep(Duration::from_millis(2));
            self.frame(vec![]);
        }
        self.frame(vec![]);
    }

    pub fn act(&mut self, action: ListAction) {
        let mut asset = Asset {
            path: Path::new("assets/woods.placement"),
            project: Path::new("."),
            text: &mut self.text,
            view: None,
        };
        self.editor.act(&mut asset, action);
    }

    pub fn file(&self) -> PlacementFile {
        let (file, fixes) = PlacementFile::read(&self.text);
        assert!(fixes.is_empty(), "{fixes:?}");
        file
    }

    pub fn change(&mut self, rule: &str, field: &str, setting: Setting) {
        let mut file = self.file();
        file.rules
            .iter_mut()
            .find(|x| x.id == rule)
            .unwrap()
            .set(field, setting);
        self.text = file.write();
    }

    pub fn placed(&self) -> usize {
        self.editor.outcome().unwrap().placed.items.len()
    }

    // every text on the screen, and where
    pub fn texts(&mut self) -> Vec<(String, egui::Pos2)> {
        fn collect(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
            match shape {
                egui::Shape::Text(x) => out.push((x.galley.text().to_string(), x.pos)),
                egui::Shape::Vec(list) => list.iter().for_each(|x| collect(x, out)),
                _ => {}
            }
        }
        let mut out = vec![];
        for clipped in self.frame(vec![]).shapes {
            collect(&clipped.shape, &mut out);
        }
        out
    }

    pub fn words(&mut self) -> String {
        let texts: Vec<String> = self.texts().into_iter().map(|x| x.0).collect();
        texts.join("\n")
    }

    pub fn find(&mut self, text: &str) -> Option<egui::Pos2> {
        self.texts().into_iter().find(|x| x.0 == text).map(|x| x.1)
    }
}
