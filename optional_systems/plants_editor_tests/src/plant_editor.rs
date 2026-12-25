#[cfg(test)]
mod tests {
    use crate::gpu::gpu;
    use curio_editor_api::egui::{self, Ui, Vec2};
    use curio_editor_api::{Asset, AssetEditor, AssetView, Drawing, ViewOptions, ViewResponse};
    use plants_core::{LayerType, PlantFile, STARTING_POINTS};
    use plants_editor::{LayerAction, PlantEditor, Selection};
    use std::path::Path;

    // the editor's view, keeping what it was asked to draw and clicking where it is told
    #[derive(Default)]
    struct View {
        drawn: Vec<(Drawing, ViewOptions)>,
        click: Option<usize>,
        lowest: f32,
    }

    impl AssetView for View {
        fn show(&mut self, ui: &mut Ui, size: Vec2, drawing: &Drawing, options: &ViewOptions) -> ViewResponse {
            let (_, response) = ui.allocate_exact_size(size, egui::Sense::click());
            self.lowest = self.lowest.max(response.rect.bottom());
            self.drawn.push((drawing.clone(), options.clone()));
            let picked = if options.still { None } else { self.click.take() };
            ViewResponse {
                response,
                camera: ([0.0; 3], [0.0; 3]),
                picked,
                to_screen: Box::new(|_| None),
            }
        }
    }

    fn frame(editor: &mut PlantEditor, text: &mut String, view: &mut View) {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut asset = Asset {
                    path: Path::new("assets/oak.plant"),
                    project: Path::new("."),
                    text,
                    view: Some(view),
                };
                editor.show(ui, &mut asset);
            });
            egui::SidePanel::right("inspector").show(ctx, |ui| {
                let mut asset = Asset {
                    path: Path::new("assets/oak.plant"),
                    project: Path::new("."),
                    text,
                    view: None,
                };
                editor.show_inspector(ui, &mut asset);
            });
        });
    }

    // the plant's own triangles in the main view's last drawing, leaving out the ground, figure and walls
    fn plant_triangles(view: &View) -> usize {
        let (drawing, _) = view.drawn.iter().rev().find(|(_, o)| !o.still).unwrap();
        drawing
            .meshes
            .iter()
            .filter(|m| m.object < 10_000)
            .map(|m| m.mesh.indices.len() / 3)
            .sum()
    }

    #[test]
    fn the_view_follows_the_file_as_it_is_edited_before_it_is_saved() {
        if !gpu() {
            println!("no gpu adapter: the plant editor test is skipped");
            return;
        }
        let mut editor = PlantEditor::default();
        let mut text = STARTING_POINTS[0].1.to_string();
        let mut view = View::default();
        frame(&mut editor, &mut text, &mut view);
        let before = plant_triangles(&view);
        assert!(before > 500);
        assert!(view.drawn.iter().filter(|(_, o)| o.still).count() >= 6, "the seeds strip shows six plants");
        assert!(view.lowest <= 900.0, "the seeds strip is below the window: {}", view.lowest);
        // as a slider would leave it mid-drag: only the text in memory changes
        text = text.replacen("count: 6", "count: 2", 1);
        frame(&mut editor, &mut text, &mut view);
        assert!(plant_triangles(&view) < before);
    }

    #[test]
    fn a_click_on_the_plant_chooses_its_layer() {
        if !gpu() {
            return;
        }
        let mut editor = PlantEditor::default();
        let mut text = STARTING_POINTS[0].1.to_string();
        let mut view = View::default();
        frame(&mut editor, &mut text, &mut view);
        let (drawing, _) = view.drawn.iter().find(|(_, o)| !o.still).unwrap();
        // the oak's layers, parents first: trunk, boughs, twigs, leaves
        assert!(drawing.meshes.iter().any(|m| m.object == 2));
        view.click = Some(2);
        frame(&mut editor, &mut text, &mut view);
        assert_eq!(*editor.selection(), Selection::Layer(vec![0, 0, 0]));
    }

    #[test]
    fn a_tree_is_made_from_an_empty_file_without_typing_in_it() {
        if !gpu() {
            return;
        }
        let mut editor = PlantEditor::default();
        let starts = editor.starting_points();
        assert_eq!(starts.len(), STARTING_POINTS.len() + 1);
        let mut text = starts[0].1.clone();
        let mut view = View::default();
        frame(&mut editor, &mut text, &mut view);
        let mut act = |editor: &mut PlantEditor, text: &mut String, action| {
            let mut asset = Asset {
                path: Path::new("assets/oak.plant"),
                project: Path::new("."),
                text,
                view: None,
            };
            editor.act(&mut asset, action);
        };
        act(&mut editor, &mut text, LayerAction::Add(None, LayerType::Trunk));
        act(&mut editor, &mut text, LayerAction::Add(Some(vec![0]), LayerType::Branch));
        act(&mut editor, &mut text, LayerAction::Add(Some(vec![0, 0]), LayerType::Cluster));
        act(&mut editor, &mut text, LayerAction::Duplicate(vec![0, 0]));
        act(&mut editor, &mut text, LayerAction::Copy(vec![0, 0, 0]));
        act(&mut editor, &mut text, LayerAction::Paste(Some(vec![0, 1])));
        act(&mut editor, &mut text, LayerAction::Move(vec![0, 1], Some(vec![0, 0])));
        act(&mut editor, &mut text, LayerAction::Rename(vec![0], "Old trunk".to_string()));
        let (plant, fixes) = PlantFile::read(&text);
        assert!(fixes.is_empty(), "{fixes:?}");
        let kinds: Vec<(LayerType, usize)> = plant
            .all_layers()
            .iter()
            .map(|(x, d)| (x.kind, *d))
            .collect();
        assert_eq!(kinds, vec![(LayerType::Trunk, 0), (LayerType::Branch, 1), (LayerType::Cluster, 2), (LayerType::Branch, 2), (LayerType::Cluster, 3), (LayerType::Cluster, 3)]);
        let ids: Vec<String> = plant
            .all_layers()
            .iter()
            .map(|(x, _)| x.id.clone())
            .collect();
        assert!(
            ids.iter()
                .all(|id| ids.iter().filter(|x| *x == id).count() == 1),
            "{ids:?}"
        );
        assert_eq!(plant.layers[0].name, "Old trunk");
        frame(&mut editor, &mut text, &mut view);
        assert!(plant_triangles(&view) > 0);
        // a trunk cannot go on a branch, nor a branch on a leaf cluster
        let before = text.clone();
        act(&mut editor, &mut text, LayerAction::Move(vec![0], Some(vec![0, 0])));
        act(&mut editor, &mut text, LayerAction::Add(Some(vec![0, 0, 0]), LayerType::Branch));
        assert_eq!(text, before);
    }

    #[test]
    fn a_layer_is_renamed_by_typing_and_enter() {
        if !gpu() {
            return;
        }
        let ctx = egui::Context::default();
        let mut editor = PlantEditor::default();
        let mut text = STARTING_POINTS[0].1.to_string();
        let mut view = View::default();
        let mut run = |editor: &mut PlantEditor, text: &mut String, events: Vec<egui::Event>| {
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0)));
            let _ = ctx.run(egui::RawInput { screen_rect, events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut asset = Asset {
                        path: Path::new("assets/oak.plant"),
                        project: Path::new("."),
                        text,
                        view: Some(&mut view),
                    };
                    editor.show(ui, &mut asset);
                });
            });
        };
        run(&mut editor, &mut text, vec![]);
        let mut asset = Asset {
            path: Path::new("assets/oak.plant"),
            project: Path::new("."),
            text: &mut text,
            view: None,
        };
        editor.act(&mut asset, LayerAction::StartRename(vec![0]));
        run(&mut editor, &mut text, vec![]);
        run(&mut editor, &mut text, vec![egui::Event::Text(" old".to_string())]);
        let key = |pressed| egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        run(&mut editor, &mut text, vec![key(true)]);
        run(&mut editor, &mut text, vec![key(false)]);
        assert!(PlantFile::read(&text).0.layers[0].name.contains("old"), "the name was not kept");
    }
}
