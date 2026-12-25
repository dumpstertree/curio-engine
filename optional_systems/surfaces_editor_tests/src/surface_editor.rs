#[cfg(test)]
mod tests {
    use crate::desk::Desk;
    use crate::gpu::gpu;
    use curio_editor_api::AssetEditor;
    use curio_editor_api::egui;
    use std::path::PathBuf;
    use std::sync::Arc;
    use surfaces_core::{LayerType, STARTING_POINTS, SurfaceFile};
    use surfaces_editor::{Selection, StandOn, SurfaceAction, SurfaceEditor, TRY_PLACES, ViewMode};

    const SLABS: &str = STARTING_POINTS[0].1;

    // a project with a picture, a wall's mesh and a space in it
    fn project(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("curio_surfaces_{name}_{}", std::process::id()));
        std::fs::create_dir_all(root.join("assets")).unwrap();
        // a white dot
        let png = [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 255, 255, 63, 0, 5, 254, 2, 254, 13, 239, 70, 184, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        std::fs::write(root.join("assets/sun.png"), png).unwrap();
        std::fs::write(root.join("assets/wall.glb"), wall()).unwrap();
        let space = placement_core::sample_space("Connected rooms").unwrap();
        std::fs::write(root.join("assets/rooms.space"), space.write()).unwrap();
        root
    }

    // a flat wall 4 by 3 metres as a .glb
    fn wall() -> Vec<u8> {
        let corners: [[f32; 3]; 4] = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0], [0.0, 3.0, 0.0]];
        let mut bin: Vec<u8> = corners
            .iter()
            .flatten()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        bin.extend([0u32, 1, 2, 0, 2, 3].iter().flat_map(|x| x.to_le_bytes()));
        let mut json = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"buffers":[{"byteLength":72}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":48},{"buffer":0,"byteOffset":48,"byteLength":24}],"accessors":[{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[4,3,0]},{"bufferView":1,"componentType":5125,"count":6,"type":"SCALAR"}]}"#
            .as_bytes()
            .to_vec();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut out = vec![];
        out.extend(b"glTF");
        out.extend(2u32.to_le_bytes());
        out.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        out
    }

    fn is_same(a: &[curio_editor_api::DrawnMesh], b: &[curio_editor_api::DrawnMesh]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(&a.mesh, &b.mesh))
    }

    #[test]
    fn the_view_follows_the_file_as_it_is_edited_before_it_is_saved() {
        let Some(_turn) = gpu() else {
            println!("no gpu adapter: the surface editor tests are skipped");
            return;
        };
        let mut desk = Desk::new(SLABS);
        desk.settle();
        let before = desk.shown();
        assert_eq!(before.len(), 1);
        for _ in 0..8 {
            desk.frame(vec![]);
        }
        // made once, and not every frame
        assert!(is_same(&before, &desk.shown()));
        assert_eq!(desk.view.drawn.iter().filter(|(_, o)| o.still).count(), 5, "the strip shows five ages");
        assert!(desk.view.lowest <= 1800.0, "the strip is below the window: {}", desk.view.lowest);
        // as a slider would leave it mid-drag: only the text in memory changes
        desk.text = desk.text.replacen("gap: 0.09", "gap: 0.3", 1);
        desk.frame(vec![]);
        assert!(!is_same(&before, &desk.shown()));
        // looking at it changes nothing in the file
        assert_eq!(desk.text, SLABS.replacen("gap: 0.09", "gap: 0.3", 1));
    }

    #[test]
    fn it_is_seen_from_a_persons_height_where_a_floor_meets_two_walls_and_a_column() {
        let Some(_turn) = gpu() else { return };
        for place in TRY_PLACES {
            let mut desk = Desk::new(SLABS);
            desk.editor.try_on(place, StandOn::Room);
            desk.settle();
            assert!((desk.view.camera.0[1] - 1.65).abs() < 0.01);
            let vertices: Vec<_> = desk
                .shown()
                .iter()
                .flat_map(|m| m.mesh.vertices.clone())
                .collect();
            let looks = |n: [f32; 3]| vertices.iter().any(|v| v.normal == n);
            assert!(looks([0.0, 1.0, 0.0]) && looks([1.0, 0.0, 0.0]) && looks([0.0, 0.0, 1.0]), "{place}");
            assert!(
                vertices
                    .iter()
                    .any(|v| v.normal[0] < -0.1 && v.normal[1] == 0.0),
                "{place}: no column"
            );
            assert!(desk.words().contains("Nothing had to be put right"), "{place}");
            for (on, count) in [(StandOn::Floor, 4), (StandOn::Wall, 4)] {
                desk.editor.try_on(place, on);
                desk.settle();
                assert_eq!(desk.shown()[0].mesh.vertices.len(), count);
            }
            desk.editor.try_on(place, StandOn::Column);
            desk.settle();
            assert!(
                desk.shown()[0]
                    .mesh
                    .vertices
                    .iter()
                    .all(|v| v.normal[1] == 0.0)
            );
        }
    }

    #[test]
    fn a_wall_is_made_from_an_empty_file_without_typing_in_it() {
        let Some(_turn) = gpu() else { return };
        let starts = SurfaceEditor::default().starting_points();
        let names: Vec<&str> = starts.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(names, ["Empty", "Slabs", "Chequered tiles", "Cobbles", "Bricks", "Planks", "Metal plates", "Bare earth", "Ageing only"]);
        // with the pointer alone, on what is on the screen
        let mut desk = Desk::new(&starts[0].1);
        desk.settle();
        desk.press("", "+ Lay slabs");
        assert_eq!(desk.file().pattern.text("kind"), "slabs");
        desk.press("kind", "slabs");
        desk.press("kind", "bricks");
        assert_eq!(desk.file().pattern.text("kind"), "bricks");
        desk.press("", "+ Add layer");
        desk.press("+ Add layer", "growth");
        assert_eq!(desk.editor.selection(), Selection::Layer(0));
        desk.press("follows", "none");
        desk.press("follows", "joints");
        assert_eq!(desk.file().layers[0].text("follows"), "joints");
        // a slider dragged: how much there is
        let under = |desk: &mut Desk, name: &str| {
            let texts = desk.texts();
            texts.iter().find(|x| x.0 == name).unwrap().1.left_bottom() + egui::vec2(24.0, 14.0)
        };
        let slider = under(&mut desk, "amount");
        desk.drag(slider, egui::vec2(60.0, 0.0));
        assert!(desk.file().layers[0].number("amount") != 0.3);
        // and how old it is
        let slider = desk
            .texts()
            .iter()
            .find(|x| x.0 == "Age")
            .unwrap()
            .1
            .right_center()
            + egui::vec2(20.0, 0.0);
        desk.drag(slider, egui::vec2(70.0, 0.0));
        assert_ne!(desk.file().number("age"), 0.5);
    }

    #[test]
    fn layers_are_added_copied_moved_and_deleted() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new("format: 1\nlayers: []\n");
        for kind in LayerType::ALL {
            desk.act(SurfaceAction::Add(kind));
        }
        assert_eq!(desk.file().layers.len(), 9);
        desk.act(SurfaceAction::Duplicate(0));
        desk.act(SurfaceAction::Copy(3));
        desk.act(SurfaceAction::Paste);
        desk.act(SurfaceAction::Move(0, 4));
        desk.act(SurfaceAction::Lower(4));
        desk.act(SurfaceAction::Raise(3));
        desk.act(SurfaceAction::Rename(4, "Holes".to_string()));
        desk.act(SurfaceAction::Toggle(0));
        let file = desk.file();
        assert_eq!(file.layers.len(), 11);
        // a new name leaves the id, and so its random choices
        assert_eq!((file.layers[4].id.as_str(), file.layers[4].name.as_str(), file.layers[0].on), ("missing", "Holes", false));
        let mut ids: Vec<&str> = file.layers.iter().map(|x| x.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 11);
        desk.act(SurfaceAction::Delete(10));
        desk.act(SurfaceAction::Delete(50));
        assert_eq!(desk.file().layers.len(), 10);
        desk.settle();
        // the list shows them from the top down
        let texts = desk.texts();
        let at = |name: &str| texts.iter().find(|x| x.0 == name).unwrap().1.top();
        assert!(at("Holes  (missing)") < at("missing_2  (missing)"));
    }

    #[test]
    fn a_click_chooses_what_shows_there() {
        let Some(_turn) = gpu() else { return };
        // moss over all of the wall's foot, and bare slabs above it
        let text = "format: 1\nage: 1\npattern: { kind: slabs, size: [1, 0.8] }\nlayers: [{ id: moss, type: growth, amount: 1, needs: { foot: [0.4, 1] }, ragged: 0 }]\n";
        let mut desk = Desk::new(text);
        desk.settle();
        let click = |desk: &mut Desk, at: [f32; 3]| {
            let at = desk.view.on_screen(at);
            desk.click(at);
        };
        click(&mut desk, [2.6, 0.15, 0.0]);
        assert_eq!(desk.editor.selection(), Selection::Layer(0));
        click(&mut desk, [2.5, 2.0, 0.0]);
        assert_eq!(desk.editor.selection(), Selection::Pattern);
        let first = desk.editor.piece().unwrap();
        // it is outlined
        let plain = {
            desk.act(SurfaceAction::Select(Selection::Base));
            desk.frame(vec![]);
            desk.shown()
        };
        click(&mut desk, [2.5, 2.0, 0.0]);
        desk.frame(vec![]);
        assert!(!is_same(&plain, &desk.shown()));
        assert_eq!(desk.editor.piece(), Some(first));
        click(&mut desk, [0.0, 2.2, 3.0]);
        assert_ne!(desk.editor.piece(), Some(first), "another on the other wall");
        // where nothing is there is nothing to choose
        desk.act(SurfaceAction::Select(Selection::Surface));
        click(&mut desk, [2.5, 7.0, 0.0]);
        assert_eq!(desk.editor.selection(), Selection::Surface);
        assert_eq!(desk.text, text);
    }

    #[test]
    fn each_way_of_seeing_it_is_its_own() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(SLABS);
        desk.settle();
        let mut seen = vec![];
        for mode in ViewMode::ALL {
            desk.editor.show_as(mode);
            desk.frame(vec![]);
            let shown = desk.shown();
            assert_eq!(shown[0].lit, mode == ViewMode::Lit);
            seen.push(shown);
        }
        desk.editor.show_as(ViewMode::Lit);
        for map in ["wet", "up", "foot", "paved"] {
            desk.editor.show_map(map);
            desk.frame(vec![]);
            assert!(!desk.shown()[0].lit, "a heat map is not lit");
            seen.push(desk.shown());
        }
        desk.editor.show_map("");
        desk.act(SurfaceAction::Alone(1));
        desk.frame(vec![]);
        assert!(desk.words().contains("one layer alone"));
        seen.push(desk.shown());
        desk.act(SurfaceAction::Alone(1));
        // seen from high up over a wide floor
        desk.editor.check_repeats(true);
        desk.frame(vec![]);
        assert!(desk.view.camera.0[1] > 30.0);
        let wide = desk.shown();
        assert!(wide[0].mesh.vertices.iter().any(|v| v.position[0] == 48.0));
        seen.push(wide);
        for (i, a) in seen.iter().enumerate() {
            // the first two are the same picture, with light and without
            let first = if i == 0 { 2 } else { i + 1 };
            assert!(seen[first..].iter().all(|b| !is_same(a, b)), "{i}");
        }
        assert_eq!(desk.text, SLABS);
    }

    #[test]
    fn what_a_layer_would_follow_lights_up_while_its_menu_is_open() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(SLABS);
        desk.act(SurfaceAction::Select(Selection::Layer(6)));
        desk.settle();
        let before = desk.shown();
        desk.press("follows", "joints");
        desk.frame(vec![]);
        assert!(!is_same(&before, &desk.shown()));
        // pointing at another lights that up instead
        let joints = desk.shown();
        let edges = desk
            .texts()
            .iter()
            .filter(|x| x.0 == "edges")
            .map(|x| x.1.center())
            .next()
            .unwrap();
        desk.frame(vec![egui::Event::PointerMoved(edges)]);
        desk.frame(vec![]);
        desk.frame(vec![]);
        assert!(!is_same(&joints, &desk.shown()));
        desk.click(edges);
        for _ in 0..8 {
            desk.frame(vec![]);
        }
        assert_eq!(desk.file().layers[6].text("follows"), "edges");
    }

    #[test]
    fn choosing_an_age_in_the_strip_sets_the_slider() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(SLABS);
        for _ in 0..8 {
            desk.frame(vec![]);
        }
        desk.press("", "ruin");
        assert_eq!(desk.file().number("age"), 1.0);
        desk.press("", "new");
        assert_eq!(desk.file().number("age"), 0.0);
    }

    #[test]
    fn a_picture_dropped_on_it_becomes_a_mark_with_handles() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new("format: 1\nage: 0\npattern: { kind: tiles }\nlayers: []\n");
        desk.project = project("marks");
        desk.settle();
        let at = desk.view.on_screen([2.2, 1.6, 0.0]);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        // as the asset tab lets go of one
        desk.frame(vec![egui::Event::PointerMoved(at - egui::vec2(300.0, 0.0))]);
        egui::DragAndDrop::set_payload(&desk.ctx, format!("{}/assets/sun.png", desk.project.display()));
        desk.frame(vec![egui::Event::PointerMoved(at)]);
        desk.frame(vec![button(false)]);
        let file = desk.file();
        assert_eq!(file.layers.len(), 1, "{}", desk.text);
        let mark = &file.layers[0];
        assert_eq!((mark.kind(), mark.id.as_str(), mark.text("picture").as_str(), mark.text("at").as_str()), (Some(LayerType::Mark), "sun", "assets/sun.png", "sign"));
        let [across, down] = mark.two("offset");
        assert!((across - 0.5).abs() < 0.03 && (down - 0.2).abs() < 0.03, "{across} {down}");
        desk.settle();
        assert!(desk.words().contains("Nothing had to be put right"));
        // dragged by its middle, its corner and its knob
        let to = desk.view.on_screen([2.7, 1.6, 0.0]);
        desk.drag(at, to - at);
        let [across, down] = desk.file().layers[0].two("offset");
        assert!((across - 1.0).abs() < 0.05 && (down - 0.2).abs() < 0.05, "{across} {down}");
        let corner = desk.view.on_screen([3.2, 1.1, 0.0]);
        let middle = desk.view.on_screen([2.7, 1.6, 0.0]);
        desk.drag(corner, (corner - middle) * 0.5);
        let size = desk.file().layers[0].number("size");
        assert!((size - 1.5).abs() < 0.16, "{size}");
        let top = desk.view.on_screen([2.7, 2.35, 0.0]);
        let knob = top + (top - middle) * 0.35 + (top - middle).normalized() * 8.0;
        desk.drag(knob, egui::vec2(20.0, 0.0));
        assert!(desk.file().layers[0].number("turn") > 5.0);
        // anything else dropped is left alone
        egui::DragAndDrop::set_payload(&desk.ctx, "assets/wall.glb".to_string());
        desk.frame(vec![egui::Event::PointerMoved(at)]);
        desk.frame(vec![button(false)]);
        assert_eq!(desk.file().layers.len(), 1);
        std::fs::remove_dir_all(&desk.project).unwrap();
    }

    #[test]
    fn it_is_tried_on_a_mesh_and_in_a_space_of_the_project() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(STARTING_POINTS[7].1);
        desk.project = project("places");
        desk.settle();
        desk.editor
            .try_on("Lit by a lamp", StandOn::Mesh("assets/wall.glb".to_string()));
        desk.settle();
        // the layers just off the mesh, which is shown under them
        let shown = desk.shown();
        assert!(
            shown[0]
                .mesh
                .vertices
                .iter()
                .all(|v| (v.position[2] - 0.01).abs() < 1e-4)
        );
        let (drawing, _) = desk.view.drawn.iter().rev().find(|x| !x.1.still).unwrap();
        assert_eq!(drawing.meshes.len(), 2);
        desk.editor.try_on("assets/rooms.space", StandOn::Room);
        desk.settle();
        let reach = desk
            .shown()
            .iter()
            .flat_map(|m| {
                m.mesh
                    .vertices
                    .iter()
                    .map(|v| v.position[0])
                    .collect::<Vec<_>>()
            })
            .fold(0.0, f32::max);
        assert!(reach > 30.0, "{reach}");
        // a file that is not there is said, and an empty room shown
        desk.editor.try_on("assets/gone.space", StandOn::Room);
        desk.settle();
        assert!(desk.words().contains("things were put right"));
        assert!(!desk.shown().is_empty());
        std::fs::remove_dir_all(&desk.project).unwrap();
    }

    #[test]
    fn it_says_what_it_costs_and_what_was_put_right() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new("format: 1\npattern: { kind: slabs }\nlayers: []\nnonsense: 4\n");
        desk.settle();
        let words = desk.words();
        for wanted in ["1 picture", " px", " MB", " ms", "triangles", "1 things were put right"] {
            assert!(words.contains(wanted), "no `{wanted}` in {words}");
        }
    }

    #[test]
    fn undo_and_other_edits_of_the_text_are_followed() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(SLABS);
        desk.act(SurfaceAction::Select(Selection::Layer(6)));
        desk.act(SurfaceAction::Alone(6));
        desk.settle();
        // the editor puts an older text back under it
        desk.text = "format: 1\nlayers: [{ id: a, type: stain }]\n".to_string();
        desk.settle();
        assert_eq!(desk.editor.selection(), Selection::Pattern);
        desk.text = "broken: [".to_string();
        desk.settle();
        assert_eq!(desk.text, "broken: [");
        assert_eq!(SurfaceFile::read(&desk.text).1.len(), 1);
    }

    #[test]
    fn keys_delete_duplicate_copy_and_paste() {
        let Some(_turn) = gpu() else { return };
        let mut desk = Desk::new(SLABS);
        desk.act(SurfaceAction::Select(Selection::Layer(0)));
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
        assert_eq!(desk.file().layers.len(), 8);
        desk.frame(vec![egui::Event::Copy]);
        desk.frame(vec![egui::Event::Paste("x".to_string())]);
        assert_eq!(desk.file().layers.len(), 9);
        desk.frame(vec![key(egui::Key::Delete, egui::Modifiers::NONE)]);
        assert_eq!(desk.file().layers.len(), 8);
    }
}
