#[cfg(test)]
mod tests {
    use crate::desk::Desk;
    use crate::gpu::gpu;
    use covers_core::{CoverFile, ElementType, STARTING_POINTS};
    use covers_editor::{CoverAction, CoverEditor, Selection, ViewMode};
    use curio_editor_api::AssetEditor;
    use curio_editor_api::egui;

    const MEADOW: &str = STARTING_POINTS[1].1;

    #[test]
    fn the_view_follows_the_file_as_it_is_edited_before_it_is_saved() {
        let Some(_turn) = gpu() else {
            println!("no gpu adapter: the cover editor tests are skipped");
            return;
        };
        let mut desk = Desk::new(MEADOW);
        desk.settle();
        let before = desk.triangles();
        assert!(before > 50_000, "{before}");
        for _ in 0..8 {
            desk.frame(vec![]);
        }
        assert!(desk.view.drawn.iter().filter(|(_, o)| o.still).count() >= 6, "the seeds strip shows six");
        assert!(desk.view.lowest <= 1400.0, "the seeds strip is below the window: {}", desk.view.lowest);
        // as a slider would leave it mid-drag: only the text in memory changes
        desk.text = desk.text.replacen("density: 190", "density: 20", 1);
        desk.frame(vec![]);
        assert!(desk.triangles() < before / 2);
        // looking at it changes nothing in the file
        assert_eq!(desk.text, MEADOW.replacen("density: 190", "density: 20", 1));
    }

    #[test]
    fn it_is_first_seen_from_a_persons_height_looking_across() {
        let Some(_turn) = gpu() else { return };
        for space in ["Empty field", "Hills", "Connected rooms", "Street"] {
            let mut desk = Desk::new(MEADOW);
            desk.editor.try_on(space);
            desk.settle();
            let (eye, target) = desk.view.camera;
            let away = (eye[0] - target[0]).hypot(eye[2] - target[2]);
            assert!(away > 5.0, "{space}: {eye:?} {target:?}");
            // over the ground it stands on, which on a hill is not at the height of what it looks at
            assert!(space == "Hills" || (eye[1] - 1.65).abs() < 0.01, "{space}: {eye:?}");
            assert!(desk.triangles() > 10_000, "{space}");
            for _ in 0..8 {
                desk.frame(vec![]);
            }
            // and so is every seed, on a slope as well
            let strip: Vec<_> = desk.view.drawn.iter().filter(|(_, o)| o.still).collect();
            assert!(strip.len() >= 6, "{space}");
            assert!(
                strip
                    .iter()
                    .all(|(d, _)| d.meshes.iter().any(|m| m.object < 1_000_000)),
                "{space}"
            );
        }
    }

    #[test]
    fn a_meadow_is_made_from_an_empty_file_without_typing_in_it() {
        let Some(_turn) = gpu() else { return };
        let starts = CoverEditor::default().starting_points();
        let names: Vec<&str> = starts.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(names, ["Empty", "Lawn", "Meadow", "Dry grass", "Moss", "Clover", "Leaf litter", "Gravel", "Snow crust", "Fur"]);
        // with the pointer alone, on what is on the screen
        let mut desk = Desk::new(&starts[0].1);
        desk.settle();
        assert_eq!(desk.triangles(), 0);
        desk.press("", "+ Add field");
        desk.press("", "+ Add field");
        desk.press("", "+ Add strands");
        desk.settle();
        assert!(desk.triangles() > 1000);
        // height follows the first field: its menu is the first under it
        desk.press("height", "none");
        desk.press("height", "field");
        desk.press("bend", "none");
        desk.press("bend", "field_2");
        desk.press("", "+ Add layer");
        desk.press("+ Add layer", "card");
        let file = desk.file();
        assert_eq!((file.layers.len(), file.patterns.len()), (2, 2));
        assert_eq!(file.layers[0].follows(), [("bend", "field_2"), ("height", "field")]);
        assert_eq!(file.layers[1].element(), Some(ElementType::Card));
        // a slider dragged: the cards' density
        let slider = desk
            .texts()
            .iter()
            .find(|x| x.0 == "density")
            .unwrap()
            .1
            .left_bottom()
            + egui::vec2(24.0, 14.0);
        desk.drag(slider, egui::vec2(60.0, 0.0));
        assert_ne!(desk.file().layers[1].number("density"), 100.0);
        desk.settle();
        assert!(desk.triangles() > 5000);
    }

    #[test]
    fn layers_and_fields_are_added_copied_moved_and_deleted() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new("format: 1\nlayers: []\n");
        for element in ElementType::ALL {
            desk.act(CoverAction::AddLayer(element));
        }
        desk.act(CoverAction::Duplicate(Selection::Layer(0)));
        desk.act(CoverAction::Copy(Selection::Layer(2)));
        desk.act(CoverAction::Paste);
        desk.act(CoverAction::Move(Selection::Layer(0), Selection::Layer(3)));
        desk.act(CoverAction::Up(Selection::Layer(3)));
        desk.act(CoverAction::Rename(Selection::Layer(2), "Tall ones".to_string()));
        desk.act(CoverAction::Toggle(0));
        let file = desk.file();
        assert_eq!(file.layers.len(), 6);
        // a new name leaves the id, and so its random choices
        assert_eq!((file.layers[2].id.as_str(), file.layers[2].name.as_str(), file.layers[0].on), ("strand", "Tall ones", false));
        let mut ids: Vec<&str> = file.layers.iter().map(|x| x.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 6);
        desk.act(CoverAction::Delete(Selection::Layer(5)));
        desk.act(CoverAction::Delete(Selection::Layer(50)));
        assert_eq!(desk.file().layers.len(), 5);
        desk.settle();

        // a field's name is what follows it, so that changes with it, and goes when it does
        let mut desk = Desk::new(MEADOW);
        desk.act(CoverAction::Rename(Selection::Field(0), "swell".to_string()));
        assert_eq!(desk.file().layers[0].value("height").by, "swell");
        desk.act(CoverAction::Rename(Selection::Field(0), "lean".to_string()));
        assert_eq!(desk.file().patterns[0].id, "swell", "that name is taken");
        desk.act(CoverAction::Delete(Selection::Field(0)));
        let file = desk.file();
        assert_eq!(file.layers[0].value("height").by, "");
        assert!(!desk.text.contains("swell"), "{}", desk.text);
        // pasted into a cover without the fields it follows
        desk.act(CoverAction::Copy(Selection::Layer(0)));
        desk.text = "format: 1\nlayers: []\n".to_string();
        desk.act(CoverAction::Paste);
        assert!(desk.file().layers[0].follows().is_empty());
    }

    #[test]
    fn a_click_chooses_a_layer_and_it_can_be_shown_alone() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(MEADOW);
        desk.settle();
        desk.view.click = Some(1);
        desk.frame(vec![]);
        assert_eq!(desk.editor.selection(), Selection::Layer(1));
        desk.frame(vec![]);
        let shown = desk.shown(false);
        assert!(shown.iter().all(|m| (m.tint[0] > 1.0) == (m.object == 1)));
        desk.act(CoverAction::Alone(1));
        desk.frame(vec![]);
        let alone = desk.shown(false);
        assert!(!alone.is_empty() && alone.iter().all(|m| m.object == 1));
        desk.act(CoverAction::Alone(1));
        for mode in ViewMode::ALL {
            desk.editor.show_as(mode);
            desk.frame(vec![]);
            let shown = desk.shown(false);
            assert_eq!(shown.is_empty(), matches!(mode, ViewMode::Thickness | ViewMode::Ground), "{mode:?}");
            assert!(shown.iter().all(|m| m.texture.is_some()) == (mode == ViewMode::Lit) || shown.is_empty(), "{mode:?}");
        }
        assert_eq!(desk.text, MEADOW);
    }

    #[test]
    fn a_field_is_a_heat_map_whose_size_is_dragged() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(MEADOW);
        desk.settle();
        desk.act(CoverAction::Select(Selection::Field(0)));
        desk.frame(vec![]);
        assert!(desk.shown(false).is_empty(), "the ground alone is shown");
        assert!(desk.words().contains("4.00 m"));
        // the handle is a field's size to the right of what the camera looks at
        let (eye, target) = desk.view.camera;
        let away = [target[0] - eye[0], target[2] - eye[2]];
        let l = away[0].hypot(away[1]);
        let end = [target[0] - away[1] / l * 4.0, 0.03, target[2] + away[0] / l * 4.0];
        let (from, to) = (desk.view.on_screen([target[0], 0.03, target[2]]), desk.view.on_screen(end));
        desk.drag(to, (to - from) * 0.5);
        let size = desk.file().patterns[0].number("size");
        assert!((size - 6.0).abs() < 0.5, "{size}");
    }

    #[test]
    fn one_element_is_shown_close_up_with_handles_for_its_shape() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new("format: 1\nlayers: [{ id: a, element: strand, height: 1, width: 0.1, bend: 0.2 }, { id: b, element: chip, size: 1 }, { id: c, element: card, size: 1 }]\n");
        desk.act(CoverAction::CloseUp(Some(0)));
        desk.view.scale = 200.0;
        desk.settle();
        assert_eq!(desk.shown(false).len(), 1, "one mesh of one element");
        let top = desk.view.on_screen([0.0, 1.0, 0.0]);
        desk.drag(top, egui::vec2(0.0, -50.0));
        let height = desk.file().layers[0].number("height");
        assert!((height - 1.25).abs() < 0.03, "{height}");
        // the handle that bends it is at its tip, wherever that is now
        let mesh = desk.shown(false)[0].mesh.clone();
        let tip = mesh
            .vertices
            .iter()
            .max_by(|a, b| a.position[1].total_cmp(&b.position[1]))
            .unwrap()
            .position;
        let at = desk.view.on_screen(tip);
        desk.drag(at, egui::vec2(60.0, 0.0));
        let bend = desk.file().layers[0].number("bend");
        assert!(bend > 0.35, "{bend}");
        // choosing another layer shows one of its own
        desk.act(CoverAction::Select(Selection::Layer(1)));
        desk.settle();
        assert!(desk.shown(false).iter().all(|m| m.object == 1));
        let side = desk.view.on_screen([0.5, 0.0, 0.0]);
        desk.drag(side, egui::vec2(40.0, 0.0));
        let size = desk.file().layers[1].number("size");
        assert!((size - 1.4).abs() < 0.05, "{size}");
        desk.act(CoverAction::CloseUp(None));
        desk.view.scale = 20.0;
        desk.settle();
        assert!(desk.shown(false).len() > 3);
    }

    #[test]
    fn near_and_far_are_seen_side_by_side_from_one_place() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(MEADOW);
        desk.settle();
        desk.editor.split_at(Some(20.0));
        desk.frame(vec![]);
        desk.frame(vec![]);
        let triangles = |list: Vec<curio_editor_api::DrawnMesh>| -> usize { list.iter().map(|m| m.mesh.indices.len() / 3).sum() };
        let (near, far) = (triangles(desk.shown(false)), triangles(desk.shown(true)));
        assert!(far > 0 && far < near / 2, "{near} {far}");
        let place = desk
            .view
            .drawn
            .iter()
            .rev()
            .find(|x| x.1.key.ends_with("#far"))
            .unwrap()
            .1
            .look;
        assert_eq!(place, Some(desk.view.camera));
        assert!(desk.words().contains("as it is 20 m away"));
        // past the last step only the ground is left
        desk.editor.split_at(Some(40.0));
        desk.frame(vec![]);
        assert!(desk.shown(true).is_empty());
    }

    #[test]
    fn it_says_what_it_costs_and_what_was_put_right() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new("format: 1\nmax_triangles: 100\nlayers: [{ id: blades, element: strand, density: 200 }, { id: bits, element: chip, density: 5 }]\nnonsense: 4\n");
        desk.settle();
        let words = desk.words();
        for wanted in ["elements drawn of", "triangles", " ms", "near, ", "over the budget of 100; blades costs the most", "1 things were put right", "blades", "bits"] {
            assert!(words.contains(wanted), "no `{wanted}` in {words}");
        }
        // the whole field, by the density: 40 metres a side, thinner at its edge
        let count: usize = words
            .lines()
            .find(|x| x.contains("elements drawn of"))
            .and_then(|x| x.split(" of ").nth(1))
            .unwrap()
            .replace(',', "")
            .parse()
            .unwrap();
        assert!((300_000..330_000).contains(&count), "{count}");
    }

    #[test]
    fn a_cover_too_thick_to_show_at_once_does_not_stop_the_editor() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new("format: 1\nfar: 2000\nnear: 1000\nlayers: [{ id: a, element: strand, density: 4000 }, { id: b, element: strand, density: 4000 }]\n");
        desk.settle();
        assert!(desk.triangles() > 100_000 && desk.triangles() < 8_000_000);
        assert!(desk.words().contains("only the nearest is"));
    }

    #[test]
    fn undo_and_other_edits_of_the_text_are_followed() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(MEADOW);
        desk.act(CoverAction::CloseUp(Some(2)));
        desk.settle();
        // the editor puts an older text back under it
        desk.text = "format: 1\nlayers: [{ id: a, element: strand }]\n".to_string();
        desk.settle();
        assert!(desk.shown(false).len() > 3);
        desk.text = "broken: [".to_string();
        desk.settle();
        assert_eq!((desk.text.as_str(), desk.triangles()), ("broken: [", 0));
        assert_eq!(CoverFile::read(&desk.text).1.len(), 1);
    }

    #[test]
    fn keys_delete_duplicate_copy_and_paste() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(MEADOW);
        desk.act(CoverAction::Select(Selection::Layer(0)));
        desk.settle();
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        desk.frame(vec![egui::Event::PointerMoved(desk.view.middle)]);
        desk.frame(vec![key(egui::Key::D, egui::Modifiers::COMMAND)]);
        assert_eq!(desk.file().layers.len(), 4);
        desk.frame(vec![egui::Event::Copy]);
        desk.frame(vec![egui::Event::Paste("x".to_string())]);
        assert_eq!(desk.file().layers.len(), 5);
        desk.frame(vec![key(egui::Key::Delete, egui::Modifiers::NONE)]);
        assert_eq!(desk.file().layers.len(), 4);
    }
}
