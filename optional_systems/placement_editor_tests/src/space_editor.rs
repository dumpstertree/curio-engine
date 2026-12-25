#[cfg(test)]
mod tests {
    use curio_editor_api::egui::{self, Event, PointerButton, Pos2};
    use curio_editor_api::{Asset, AssetEditor};
    use placement_core::Space;
    use placement_editor::{PlacementEditor, SpaceEditor, Tool};
    use std::path::Path;

    struct Desk {
        ctx: egui::Context,
        editor: SpaceEditor,
        text: String,
        time: f64,
    }

    impl Desk {
        fn new(space: &Space) -> Desk {
            let mut desk = Desk {
                ctx: egui::Context::default(),
                editor: SpaceEditor::default(),
                text: space.write(),
                time: 0.0,
            };
            desk.frame(vec![]);
            desk.frame(vec![]);
            desk
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let (editor, text) = (&mut self.editor, &mut self.text);
            let _ = self.ctx.run(input, |ctx| {
                egui::SidePanel::right("inspector")
                    .exact_width(280.0)
                    .show(ctx, |ui| {
                        let mut asset = Asset {
                            path: Path::new("assets/a.space"),
                            project: Path::new("."),
                            text,
                            view: None,
                        };
                        editor.show_inspector(ui, &mut asset);
                    });
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut asset = Asset {
                        path: Path::new("assets/a.space"),
                        project: Path::new("."),
                        text,
                        view: None,
                    };
                    editor.show(ui, &mut asset);
                });
            });
        }

        fn drag(&mut self, from: Pos2, to: Pos2) -> usize {
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let mut saves = 0;
            let mut last = self.text.clone();
            let mut run = |desk: &mut Desk, events| {
                desk.frame(events);
                saves += (desk.text != last) as usize;
                last = desk.text.clone();
            };
            run(self, vec![Event::PointerMoved(from)]);
            run(self, vec![button(from, true)]);
            for i in 1..=10 {
                run(self, vec![Event::PointerMoved(from + (to - from) * i as f32 / 10.0)]);
            }
            run(self, vec![button(to, false)]);
            run(self, vec![]);
            saves
        }

        fn space(&self) -> Space {
            let (space, fixes) = Space::read(&self.text);
            assert!(fixes.is_empty(), "{fixes:?}");
            space
        }
    }

    const MIDDLE: Pos2 = Pos2::new(550.0, 420.0);

    #[test]
    fn a_stroke_paints_and_is_saved_once() {
        let mut desk = Desk::new(&Space::new(20, 20, 1.0));
        for (tool, check) in [
            (Tool::Close, (|x: &Space| x.open.iter().filter(|x| !**x).count()) as fn(&Space) -> usize),
            (Tool::Raise, |x| x.height.iter().flatten().filter(|x| **x > 0.0).count()),
            (Tool::Lower, |x| x.height.iter().flatten().filter(|x| **x < 0.0).count()),
            (Tool::Tag("wet".to_string()), |x| x.tags["wet"].iter().filter(|x| **x).count()),
        ] {
            desk.editor.pick(tool.clone());
            let offset = if tool == Tool::Lower { egui::vec2(0.0, 160.0) } else { egui::Vec2::ZERO };
            assert_eq!(desk.drag(MIDDLE + offset, MIDDLE + offset + egui::vec2(60.0, 0.0)), 1, "{tool:?} is one step of undo");
            assert!((3..60).contains(&check(&desk.space())), "{tool:?} {}", check(&desk.space()));
        }
        desk.editor.pick(Tool::Open);
        desk.drag(MIDDLE, MIDDLE + egui::vec2(60.0, 0.0));
        assert!(desk.space().open.iter().all(|x| *x));
    }

    #[test]
    fn points_lines_and_areas_are_added_and_moved() {
        let mut desk = Desk::new(&Space::new(20, 20, 1.0));
        desk.editor.choose_shape("pole");
        desk.editor.pick(Tool::Point);
        assert_eq!(desk.drag(MIDDLE, MIDDLE), 1);
        let before = desk.space().shape("pole").unwrap().points[0];
        desk.editor.pick(Tool::Move);
        assert_eq!(desk.drag(MIDDLE, MIDDLE + egui::vec2(80.0, 40.0)), 1);
        let after = desk.space().shape("pole").unwrap().points[0];
        assert!(after[0] > before[0] + 1.0 && after[1] > before[1] + 0.5);

        let mut space = desk.space();
        desk.editor.choose_shape("fence");
        for (tool, corners) in [(Tool::Line, 2), (Tool::Area, 3)] {
            desk.editor.pick(tool);
            assert!(!desk.editor.finish(&mut space), "nothing was drawn yet");
            for at in [[1.0, 1.0], [5.0, 1.0], [5.0, 6.0]].iter().take(corners) {
                desk.editor.press(&mut space, *at, 0.5);
            }
            assert!(desk.editor.finish(&mut space));
        }
        let fence = space.shape("fence").unwrap();
        assert_eq!((fence.lines[0].len(), fence.areas[0].len()), (2, 3));
        desk.editor.pick(Tool::Move);
        desk.editor.press(&mut space, [5.1, 5.9], 0.5);
        assert!(desk.editor.drag(&mut space, [8.0, 8.0]));
        assert_eq!(space.shape("fence").unwrap().areas[0][2], [8.0, 8.0]);
    }

    #[test]
    fn a_space_changes_size_and_keeps_what_is_on_it() {
        let mut space = Space::new(6, 4, 1.0);
        space.open[7] = false;
        space.height = Some((0..24).map(|x| x as f32).collect());
        space.maps.insert("sun".into(), vec![0.5; 24]);
        let larger = space.resized(8, 5);
        assert!(larger.checked().1.is_empty());
        assert!(!larger.open[9] && larger.open.iter().filter(|x| !**x).count() == 1);
        assert_eq!(larger.height.as_ref().unwrap()[8 + 5], 11.0);
        assert_eq!(larger.resized(6, 4), space);
    }

    #[test]
    fn samples_open_as_new_files_and_both_types_are_offered() {
        for (name, text) in SpaceEditor::default().starting_points() {
            assert!(Space::read(&text).1.is_empty(), "{name}");
        }
        assert_eq!(SpaceEditor::default().extensions(), ["space"]);
        assert_eq!(PlacementEditor::default().extensions(), ["placement"]);
    }
}
