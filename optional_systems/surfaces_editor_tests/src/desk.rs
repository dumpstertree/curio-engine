use crate::view::View;
use curio_editor_api::egui;
use curio_editor_api::{Asset, AssetEditor, DrawnMesh};
use std::path::{Path, PathBuf};
use surfaces_core::SurfaceFile;
use surfaces_editor::{SurfaceAction, SurfaceEditor};

/// The surface designer with a file open in it, a frame at a time.
pub struct Desk {
    pub ctx: egui::Context,
    pub editor: SurfaceEditor,
    pub text: String,
    pub view: View,
    pub time: f64,
    pub project: PathBuf,
}

impl Desk {
    pub fn new(text: &str) -> Desk {
        Desk {
            ctx: egui::Context::default(),
            editor: SurfaceEditor::default(),
            text: text.to_string(),
            view: View::default(),
            time: 0.0,
            project: PathBuf::from("."),
        }
    }

    pub fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        self.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1500.0, 1800.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let (editor, text, view) = (&mut self.editor, &mut self.text, &mut self.view);
        view.drawn.clear();
        let (path, project) = (Path::new("assets/a.surface"), self.project.as_path());
        let output = self.ctx.run(input, |ctx| {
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
        });
        crate::gpu::end_frame();
        output
    }

    // the first frame of a file only frames the camera on it
    pub fn settle(&mut self) {
        for _ in 0..3 {
            self.frame(vec![]);
        }
    }

    pub fn act(&mut self, action: SurfaceAction) {
        let mut asset = Asset {
            path: Path::new("assets/a.surface"),
            project: &self.project,
            text: &mut self.text,
            view: None,
        };
        self.editor.act(&mut asset, action);
    }

    pub fn file(&self) -> SurfaceFile {
        let (file, fixes) = SurfaceFile::read(&self.text);
        assert!(fixes.is_empty(), "{fixes:?}");
        file
    }

    /// The meshes the main view shows of the surface, leaving out what stands beside it.
    pub fn shown(&self) -> Vec<DrawnMesh> {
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
            .filter(|m| m.object == 0)
            .cloned()
            .collect()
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

    /// Presses and lets go of the button at `at`.
    pub fn click(&mut self, at: egui::Pos2) {
        self.drag(at, egui::Vec2::ZERO);
    }

    /// Every word on the screen, and where it is.
    pub fn texts(&mut self) -> Vec<(String, egui::Rect)> {
        fn collect(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(x) => {
                    let rect = x.visual_bounding_rect();
                    if clip.intersects(rect) {
                        out.push((x.galley.text().to_string(), rect));
                    }
                }
                egui::Shape::Vec(list) => list.iter().for_each(|x| collect(x, clip, out)),
                _ => {}
            }
        }
        let mut out = vec![];
        for clipped in self.frame(vec![]).shapes {
            collect(&clipped.shape, clipped.clip_rect, &mut out);
        }
        out
    }

    /// Clicks the first `text` on the screen that is further down than the first `below`; an empty one is the top.
    pub fn press(&mut self, below: &str, text: &str) {
        let texts = self.texts();
        let from = if below.is_empty() {
            f32::MIN
        } else {
            texts
                .iter()
                .find(|x| x.0 == below)
                .unwrap_or_else(|| panic!("there is no `{below}`"))
                .1
                .top()
        };
        let at = texts
            .iter()
            .filter(|x| x.0 == text && x.1.top() > from)
            .min_by(|a, b| a.1.top().total_cmp(&b.1.top()))
            .unwrap_or_else(|| panic!("there is no `{text}` under `{below}` in {:?}", texts.iter().map(|x| &x.0).collect::<Vec<_>>()))
            .1
            .center();
        self.click(at);
    }

    pub fn words(&mut self) -> String {
        let texts: Vec<String> = self.texts().into_iter().map(|x| x.0).collect();
        texts.join("\n")
    }
}
