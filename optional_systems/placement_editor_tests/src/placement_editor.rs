#[cfg(test)]
mod tests {
    use curio_editor_api::egui::{self, Ui, Vec2};
    use curio_editor_api::{Asset, AssetEditor, AssetView, Drawing, ViewOptions, ViewResponse};
    use placement_core::{FIELDS, ListKind, MapType, NameKind, Owner, PlacementFile, STARTING_POINTS, Setting, Stop, sample_space};
    use placement_editor::{ListAction, PlacementEditor, Selection};
    use std::path::Path;
    use std::time::{Duration, Instant};

    // the editor's 3D view, keeping what it was asked to draw and clicking where it is told
    #[derive(Default)]
    struct View {
        drawn: Vec<Drawing>,
        click: Option<usize>,
    }

    impl AssetView for View {
        fn show(&mut self, ui: &mut Ui, size: Vec2, drawing: &Drawing, _: &ViewOptions) -> ViewResponse {
            let (_, response) = ui.allocate_exact_size(size, egui::Sense::click());
            self.drawn.push(drawing.clone());
            ViewResponse {
                response,
                picked: self.click.take(),
                to_screen: Box::new(|p| Some(egui::pos2(p[0], p[2]))),
            }
        }
    }

    struct Desk {
        ctx: egui::Context,
        editor: PlacementEditor,
        text: String,
        view: View,
        time: f64,
        tick: f64,
        lowest: f32,
    }

    impl Desk {
        fn new(text: &str) -> Desk {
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

        fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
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
        fn settle(&mut self) {
            let start = Instant::now();
            self.frame(vec![]);
            while self.editor.is_working() {
                assert!(start.elapsed() < Duration::from_secs(30), "the space was never filled");
                std::thread::sleep(Duration::from_millis(2));
                self.frame(vec![]);
            }
            self.frame(vec![]);
        }

        fn act(&mut self, action: ListAction) {
            let mut asset = Asset {
                path: Path::new("assets/woods.placement"),
                project: Path::new("."),
                text: &mut self.text,
                view: None,
            };
            self.editor.act(&mut asset, action);
        }

        fn file(&self) -> PlacementFile {
            let (file, fixes) = PlacementFile::read(&self.text);
            assert!(fixes.is_empty(), "{fixes:?}");
            file
        }

        fn change(&mut self, rule: &str, field: &str, setting: Setting) {
            let mut file = self.file();
            file.rules
                .iter_mut()
                .find(|x| x.id == rule)
                .unwrap()
                .set(field, setting);
            self.text = file.write();
        }

        fn placed(&self) -> usize {
            self.editor.outcome().unwrap().placed.items.len()
        }

        // every text on the screen, and where
        fn texts(&mut self) -> Vec<(String, egui::Pos2)> {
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

        fn words(&mut self) -> String {
            let texts: Vec<String> = self.texts().into_iter().map(|x| x.0).collect();
            texts.join("\n")
        }

        fn find(&mut self, text: &str) -> Option<egui::Pos2> {
            self.texts().into_iter().find(|x| x.0 == text).map(|x| x.1)
        }
    }

    fn layered() -> Desk {
        Desk::new(STARTING_POINTS[3].1)
    }

    #[test]
    fn the_view_follows_the_file_before_it_is_saved() {
        let mut desk = layered();
        desk.settle();
        let before = desk.placed();
        assert!(before > 50);
        assert_eq!(desk.editor.seeds().len(), 6);
        assert!(desk.lowest <= 900.0, "the seeds strip is below the window: {}", desk.lowest);
        desk.change("tall", "max", Setting::Number(5.0));
        desk.settle();
        assert!(desk.placed() < before);
        assert!(
            desk.editor
                .seeds()
                .iter()
                .all(|x| x.placed.items.iter().filter(|i| i.rule == "tall").count() <= 5)
        );
    }

    #[test]
    fn while_a_slider_is_dragged_the_view_follows_and_the_strip_waits() {
        let mut desk = layered();
        desk.settle();
        desk.act(ListAction::Select(ListKind::Maps, "by_river".into()));
        // the slider is under its field's name
        let label = desk.find("range").expect("the range is shown");
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let from = label + egui::vec2(40.0, 26.0);
        let strip = |desk: &Desk| {
            desk.editor
                .seeds()
                .iter()
                .map(|x| x.key)
                .collect::<Vec<_>>()
        };
        let (before, seeds, text) = (desk.placed(), strip(&desk), desk.text.clone());
        desk.tick = 0.01;
        desk.frame(vec![egui::Event::PointerMoved(from)]);
        desk.frame(vec![button(from, true)]);
        let to = from + egui::vec2(45.0, 0.0);
        desk.frame(vec![egui::Event::PointerMoved(to)]);
        assert_ne!(desk.text, text, "the slider was not found");
        for _ in 0..40 {
            desk.frame(vec![]);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_ne!(desk.placed(), before, "the view follows");
        assert_eq!(strip(&desk), seeds, "the strip waits");
        desk.frame(vec![button(to, false)]);
        desk.settle();
        assert!(strip(&desk).iter().all(|x| !seeds.contains(x)) && strip(&desk).len() == 6);
    }

    #[test]
    fn a_file_is_made_from_empty_to_a_filled_space_without_typing_in_it() {
        let starts = PlacementEditor::default().starting_points();
        assert_eq!(starts.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Empty", "Even scatter", "Clusters", "Along lines", "Layered"]);
        let mut desk = Desk::new(&starts[0].1);
        desk.settle();
        assert_eq!(desk.placed(), 0);
        assert!(
            desk.words()
                .contains("No rules yet. Add one, or start from an example.")
        );
        desk.act(ListAction::AddRule);
        desk.act(ListAction::AddMap(MapType::Noise));
        desk.act(ListAction::AddArea);
        desk.act(ListAction::AddGathered);
        desk.act(ListAction::Duplicate(ListKind::Rules, "rule".to_string()));
        desk.settle();
        assert!(desk.placed() > 40, "{}", desk.placed());
        let file = desk.file();
        assert_eq!((file.rules.len(), file.maps.len(), file.areas.len(), file.gathered.len()), (2, 1, 1, 1));
        assert_eq!(*desk.editor.selection(), Selection::Piece(ListKind::Rules, "rule_2".to_string()));
    }

    #[test]
    fn the_lists_rename_reorder_copy_and_ask_before_deleting_what_is_used() {
        let mut desk = layered();
        desk.settle();
        desk.act(ListAction::Rename(ListKind::Maps, "by_river".into(), "bank".into()));
        assert_eq!(desk.file().uses(NameKind::Map, "bank"), ["rule low", "rule edge", "rule open"]);
        desk.act(ListAction::Rename(ListKind::Rules, "tall".into(), "Tall ones".into()));
        assert_eq!((desk.file().rules[0].id.as_str(), desk.file().rules[0].title()), ("tall", "Tall ones"));
        desk.act(ListAction::Move(ListKind::Rules, "open".into(), Some("tall".into())));
        desk.act(ListAction::Down(ListKind::Rules, "open".into()));
        assert_eq!(
            desk.file()
                .rules
                .iter()
                .map(|x| x.id.clone())
                .collect::<Vec<_>>(),
            ["tall", "open", "low", "edge"]
        );
        let before = desk.text.clone();
        desk.act(ListAction::Delete(ListKind::Maps, "bank".into()));
        assert_eq!(desk.text, before, "it is used");
        assert!(
            desk.words()
                .contains("bank is used by rule open, rule low, rule edge")
        );
        desk.act(ListAction::DeleteAnyway(ListKind::Maps, "bank".into()));
        assert!(desk.file().find(ListKind::Maps, "bank").is_none());
        // into another file
        desk.act(ListAction::Copy(ListKind::Rules, "low".into()));
        desk.text = STARTING_POINTS[0].1.to_string();
        desk.act(ListAction::Paste);
        assert_eq!(desk.file().rules[1].id, "low");
    }

    #[test]
    fn choosing_every_piece_shows_every_field_and_changes_nothing() {
        for (name, text) in STARTING_POINTS {
            let mut desk = Desk::new(text);
            // written as the editor writes it, so a change would show
            desk.text = desk.file().write();
            let before = desk.text.clone();
            desk.settle();
            let file = desk.file();
            let mut pieces: Vec<(ListKind, String)> = ListKind::ALL
                .iter()
                .flat_map(|k| {
                    file.list(*k)
                        .iter()
                        .map(|x| (*k, x.id.clone()))
                        .collect::<Vec<_>>()
                })
                .collect();
            pieces.extend(
                file.names(NameKind::Thing)
                    .into_iter()
                    .map(|x| (ListKind::Looks, x)),
            );
            for (kind, id) in pieces {
                desk.act(ListAction::Select(kind, id.clone()));
                desk.words();
                assert_eq!(desk.text, before, "{name}: showing {id} changed the file");
            }
        }
        // the first fold is open, and says its fields as the file does
        let mut desk = layered();
        desk.settle();
        desk.act(ListAction::Select(ListKind::Rules, "tall".into()));
        let words = desk.words();
        for field in FIELDS
            .iter()
            .filter(|x| x.takes(Owner::Rule) && x.group == "What")
        {
            assert!(words.contains(&field.name.replace('_', " ")), "{} is not shown", field.name);
        }
        assert!(words.contains("open squares") && words.contains("placed"));
    }

    #[test]
    fn clicking_says_what_stopped_the_rule_and_explains_a_thing() {
        let mut desk = layered();
        desk.settle();
        let outcome = desk.editor.outcome().unwrap().clone();
        let tall = outcome
            .placed
            .items
            .iter()
            .find(|x| x.rule == "tall")
            .unwrap()
            .clone();
        desk.editor.click([tall.position[0], tall.position[2]]);
        assert_eq!(*desk.editor.selection(), Selection::Piece(ListKind::Rules, "tall".to_string()));
        let words = desk.words();
        assert!(words.contains("score ") && words.contains("patches is ") && words.contains("likes 1.00"), "{words}");
        // a square the rule needed something of that it did not have
        let report = outcome.placed.report("tall").unwrap();
        let square = (0..outcome.space.squares())
            .find(|i| {
                report.squares[*i] == Stop::Clearance
                    && outcome.placed.items.iter().all(|x| {
                        let [a, b] = outcome.space.centre(*i);
                        (x.position[0] - a).hypot(x.position[2] - b) > 1.0
                    })
            })
            .unwrap();
        desk.editor.click(outcome.space.centre(square));
        let words = desk.words();
        assert!(words.contains("river is ") && words.contains("and the rule keeps 2.00"), "{words}");
    }

    #[test]
    fn steps_show_the_space_as_a_rule_found_it() {
        let mut desk = layered();
        desk.settle();
        desk.act(ListAction::Select(ListKind::Rules, "low".into()));
        desk.editor.view_settings().step = Some(1);
        desk.editor.view_settings().map = Some("under".to_string());
        desk.editor.view_settings().why = true;
        assert!(desk.words().contains("2 of 4") && desk.words().contains("as low found it"));
        let outcome = desk.editor.outcome().unwrap().clone();
        assert!(
            outcome.placed.reports[0].maps["under"]
                .iter()
                .all(|x| *x == 0.0)
        );
        assert!(outcome.placed.reports[1].maps["under"].contains(&1.0));
        let square = outcome.placed.reports[1].maps["under"]
            .iter()
            .position(|x| *x == 1.0)
            .unwrap();
        assert!(
            desk.editor
                .square_text(&outcome, square)
                .contains("under: 1.00")
        );
        desk.editor.view_settings().step = Some(0);
        assert!(
            desk.editor
                .square_text(&outcome, square)
                .contains("under: 0.00")
        );
    }

    #[test]
    fn a_missing_game_map_can_be_given_a_stand_in_that_never_reaches_a_game() {
        let mut desk = Desk::new("maps: [ { id: wealth, type: game } ]\nrules: [ { id: a, things: { a: 1 }, needs: { wealth: [0.5, 1] } } ]\n");
        desk.settle();
        assert_eq!(desk.placed(), 0);
        desk.act(ListAction::Select(ListKind::Maps, "wealth".into()));
        assert!(desk.words().contains("STAND-IN, for the preview only"));
        desk.text
            .push_str("preview: { stand_ins: { wealth: 0.8 } }\n");
        desk.settle();
        assert!(desk.placed() > 10);
        assert!(
            desk.file()
                .place(&sample_space("Empty field").unwrap(), 1)
                .items
                .is_empty()
        );
    }

    #[test]
    fn the_3d_view_shares_the_selection() {
        let mut desk = layered();
        desk.settle();
        desk.editor.view_settings().in_3d = true;
        desk.frame(vec![]);
        let items = desk.placed();
        let things = |view: &View| {
            view.drawn
                .last()
                .unwrap()
                .meshes
                .iter()
                .filter(|x| x.object < items)
                .count()
        };
        assert_eq!(things(&desk.view), items);
        let index = desk
            .editor
            .outcome()
            .unwrap()
            .placed
            .items
            .iter()
            .position(|x| x.rule == "edge")
            .unwrap();
        desk.view.click = Some(index);
        desk.frame(vec![]);
        assert_eq!(*desk.editor.selection(), Selection::Piece(ListKind::Rules, "edge".to_string()));
        desk.editor.view_settings().alone = Some("tall".to_string());
        desk.frame(vec![]);
        assert!(things(&desk.view) < items);
    }

    #[test]
    fn a_slow_fill_never_holds_up_a_frame() {
        let folder = std::env::temp_dir().join(format!("placement_slow_{}", std::process::id()));
        std::fs::create_dir_all(folder.join("assets")).unwrap();
        let mut space = placement_core::Space::new(700, 700, 1.0);
        for i in 0..60 {
            let x = i as f32 * 11.0;
            space.add_shape(placement_core::Shape::new("wall").line(&[[x, 0.0], [x + 5.0, 650.0]]));
            space.add_shape(placement_core::Shape::new("lamp").point(x + 3.0, 300.0, 0.0));
        }
        std::fs::write(folder.join("assets/big.space"), space.write()).unwrap();
        let mut text = "maps: [ { id: lit, type: near, shape: lamp, range: 400, add: true, blocked_by: [wall] } ]\nrules: [ { id: a, things: { a: 1 }, needs: { lit: [0.1, 1] } } ]\npreview: { space: assets/big.space }\n".to_string();
        let (ctx, mut editor) = (egui::Context::default(), PlacementEditor::default());
        let mut show = |text: &mut String| {
            let start = Instant::now();
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut asset = Asset {
                        path: &folder.join("assets/a.placement"),
                        project: &folder,
                        text,
                        view: None,
                    };
                    editor.show(ui, &mut asset);
                });
            });
            (start.elapsed(), editor.is_working())
        };
        // the first also reads the space
        show(&mut text);
        let mut slowest = Duration::ZERO;
        for i in 0..20 {
            text = text.replacen("needs", if i == 0 { "chance: 0.4, needs" } else { "needs" }, 1);
            let (took, working) = show(&mut text);
            assert!(working, "the fill was meant to be slow");
            slowest = slowest.max(took);
        }
        assert!(slowest < Duration::from_millis(150), "a frame took {slowest:?}");
        std::fs::remove_dir_all(folder).ok();
    }
}
