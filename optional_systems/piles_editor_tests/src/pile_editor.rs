#[cfg(test)]
mod tests {
    use crate::desk::Desk;
    use crate::gpu::gpu;
    use curio_editor_api::AssetEditor;
    use curio_editor_api::egui;
    use piles_core::{PileFile, STARTING_POINTS, Setting, ShapeType};
    use piles_editor::{PieceAction, PileEditor, Selection, StandOn, ViewMode};

    const WALL: &str = STARTING_POINTS[2].1;
    const BONES: &str = STARTING_POINTS[3].1;

    #[test]
    fn the_view_follows_the_file_as_it_is_edited_before_it_is_saved() {
        if !gpu() {
            println!("no gpu adapter: the pile editor tests are skipped");
            return;
        }
        let mut desk = Desk::new(WALL);
        desk.settle();
        let before = desk.triangles();
        assert!(before > 500);
        assert!(desk.view.drawn.iter().filter(|(_, o)| o.still).count() >= 6, "the seeds strip shows six piles");
        assert!(desk.view.lowest <= 900.0, "the seeds strip is below the window: {}", desk.view.lowest);
        // as a slider would leave it mid-drag: only the text in memory changes
        desk.text = desk.text.replacen("count: 24", "count: 2", 1);
        desk.frame(vec![]);
        assert!(desk.triangles() < before);
        // looking at it changes nothing in the file
        assert_eq!(desk.text, WALL.replacen("count: 24", "count: 2", 1));
    }

    #[test]
    fn a_pile_is_made_from_an_empty_file_without_typing_in_it() {
        if !gpu() {
            return;
        }
        let starts = PileEditor::default().starting_points();
        let names: Vec<&str> = starts.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(names, ["Empty", "Boulder", "Rockfall", "Fallen wall", "Bone pile", "Skeleton", "Planks", "Coins", "Scrap"]);
        let mut desk = Desk::new(&starts[0].1);
        desk.settle();
        assert_eq!(desk.triangles(), 0);
        for shape in ShapeType::ALL {
            desk.act(PieceAction::AddPiece(shape));
        }
        desk.act(PieceAction::Duplicate(Selection::Piece(0)));
        desk.act(PieceAction::Copy(Selection::Piece(2)));
        desk.act(PieceAction::Paste);
        desk.act(PieceAction::Move(Selection::Piece(0), Selection::Piece(3)));
        desk.act(PieceAction::Up(Selection::Piece(3)));
        desk.act(PieceAction::Rename(Selection::Piece(2), "Big ones".to_string()));
        desk.act(PieceAction::Toggle(Selection::Piece(0)));
        let file = desk.file();
        assert_eq!(file.pieces.len(), 8);
        let mut ids: Vec<&str> = file.pieces.iter().map(|x| x.id.as_str()).collect();
        // a new name leaves the id, and so its random choices
        assert_eq!((ids[2], file.pieces[2].name.as_str(), file.pieces[0].on), ("stone", "Big ones", false));
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 8);
        desk.frame(vec![]);
        assert!(desk.triangles() > 100);
        desk.act(PieceAction::Delete(Selection::Piece(7)));
        desk.act(PieceAction::Delete(Selection::Piece(70)));
        assert_eq!(desk.file().pieces.len(), 7);
        desk.settle();
    }

    #[test]
    fn a_click_chooses_a_piece_and_lights_up_its_kind() {
        if !gpu() {
            return;
        }
        let mut desk = Desk::new(WALL);
        desk.settle();
        let last = desk.pieces().iter().map(|m| m.object).max().unwrap();
        desk.view.click = Some(last);
        desk.frame(vec![]);
        assert_eq!(desk.editor.selection(), Selection::Piece(1));
        desk.frame(vec![]);
        let pieces = desk.pieces();
        let lit = pieces.iter().filter(|m| m.tint[0] > 1.0).count();
        assert!(lit > 0 && lit < pieces.len());
        assert!(desk.words().contains("held by"));
    }

    #[test]
    fn it_can_be_built_a_piece_at_a_time_and_shown_alone() {
        if !gpu() {
            return;
        }
        let mut desk = Desk::new(WALL);
        desk.settle();
        let all = desk.pieces().len();
        desk.editor.step_to(Some(9));
        desk.frame(vec![]);
        assert_eq!(desk.pieces().len(), 9);
        assert!(desk.words().contains(&format!("9 of {all}")));
        desk.editor.step_to(None);
        desk.act(PieceAction::Alone(1));
        desk.frame(vec![]);
        assert!(desk.pieces().len() < all && !desk.pieces().is_empty());
        desk.act(PieceAction::Alone(1));
        for mode in ViewMode::ALL {
            desk.editor.show_as(mode);
            desk.frame(vec![]);
            assert_eq!(desk.pieces().len(), all, "{mode:?}");
        }
        for on in StandOn::ALL {
            desk.editor.stand_on(on);
            desk.frame(vec![]);
            assert!(!desk.pieces().is_empty(), "{on:?}");
        }
        assert_eq!(desk.text, WALL);
    }

    #[test]
    fn it_says_why_pieces_were_left_out_and_what_costs_the_most() {
        if !gpu() {
            return;
        }
        let mut desk = Desk::new("format: 1\nmax_triangles: 100\nheap: { width: 0.5, height: 0.3 }\npieces: [{ id: lumps, shape: stone, count: 60, size: 0.3 }]\nnonsense: 4\n");
        desk.settle();
        let words = desk.words();
        for wanted in ["of 60 !", "left out: it would have risen above the heap", "over the budget of 100; lumps costs the most", "1 things were put right"] {
            assert!(words.contains(wanted), "no `{wanted}` in {words}");
        }
    }

    #[test]
    fn the_heap_is_shaped_by_its_handles() {
        if !gpu() {
            return;
        }
        let mut desk = Desk::new("format: 1\nscale: 1\nheap: { width: 2, height: 1 }\npieces: [{ id: a, shape: stone, count: 4 }]\n");
        desk.act(PieceAction::Select(Selection::Pile("Heap")));
        desk.settle();
        let origin = desk.view.origin;
        // the width's is at z 1, and height's a little over the top
        desk.drag(origin + egui::vec2(40.0, 30.0), egui::vec2(20.0, 15.0));
        let width = desk.file().number("heap.width");
        assert!((width - 3.0).abs() < 0.15, "{width}");
        // that widened the pile, and so lifted the handle over it
        desk.drag(origin + egui::vec2(0.0, -100.0 - width * 6.0), egui::vec2(0.0, -50.0));
        let height = desk.file().number("heap.height");
        assert!((height - 1.5).abs() < 0.1, "{height}");
        // the end of the profile, at x half the width: up
        desk.drag(origin + egui::vec2(width * 50.0, 0.0), egui::vec2(0.0, -75.0));
        let Setting::Curve(profile) = desk.file().get("heap.profile") else { panic!() };
        assert!((profile.at(1.0) - 0.5).abs() < 0.1, "{profile:?}");
    }

    #[test]
    fn a_parts_piece_opens_on_its_own_and_its_parts_have_handles() {
        if !gpu() {
            return;
        }
        let mut desk = Desk::new(BONES);
        desk.act(PieceAction::Open(Some(2)));
        assert_eq!(desk.editor.selection(), Selection::Part(2, 0));
        desk.settle();
        let parts: std::collections::BTreeSet<usize> = desk.pieces().iter().map(|m| m.object).collect();
        assert_eq!(parts, (0..5).collect());
        desk.view.click = Some(2);
        desk.frame(vec![]);
        assert_eq!(desk.editor.selection(), Selection::Part(2, 2));
        desk.act(PieceAction::AddPart(2, ShapeType::Disc));
        desk.act(PieceAction::Duplicate(Selection::Part(2, 0)));
        assert_eq!(desk.file().pieces[2].parts.len(), 7);
        desk.act(PieceAction::Open(None));
        desk.settle();
        assert!(desk.pieces().len() > 40);

        // a block a metre across, so the handles are far apart
        let mut desk = Desk::new("format: 1\npieces: [{ id: a, shape: parts, size: 1, parts: [{ id: p, shape: block, tall: 1, wide: 1, size: 1, wear: 0 }] }]\n");
        desk.act(PieceAction::Open(Some(0)));
        desk.settle();
        // its middle is half a metre up, and the arrow along x 0.6 long
        let centre = desk.view.origin - egui::vec2(0.0, 50.0);
        desk.drag(centre + egui::vec2(60.0, 0.0), egui::vec2(30.0, 0.0));
        let at = desk.file().pieces[0].parts[0].vector("at");
        assert!((at[0] - 0.3).abs() < 0.05 && at[1] == 0.0 && at[2] == 0.0, "{at:?}");
        // it is moved, and the turning dot along x with it
        desk.drag(centre + egui::vec2(at[0] * 100.0 + 87.0, 0.0), egui::vec2(0.0, 40.0));
        let turn = desk.file().pieces[0].parts[0].vector("turn");
        assert!(turn[0].abs() > 15.0, "{turn:?}");
    }

    #[test]
    fn undo_and_other_edits_of_the_text_are_followed() {
        if !gpu() {
            return;
        }
        let mut desk = Desk::new(BONES);
        desk.act(PieceAction::Open(Some(2)));
        desk.settle();
        // the editor puts an older text back under it
        desk.text = "format: 1\npieces: [{ id: a, shape: stone }]\n".to_string();
        desk.settle();
        assert_eq!(desk.pieces().len(), 8);
        desk.text = "broken: [".to_string();
        desk.settle();
        assert_eq!((desk.text.as_str(), desk.triangles()), ("broken: [", 0));
        // and a setting put back leaves no trace in the file
        assert!(PileFile::read(&desk.text).1.len() == 1);
    }

    #[test]
    fn keys_delete_duplicate_copy_and_paste() {
        if !gpu() {
            return;
        }
        let mut desk = Desk::new(WALL);
        desk.act(PieceAction::Select(Selection::Piece(0)));
        desk.settle();
        let over = desk.view.origin;
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        desk.frame(vec![egui::Event::PointerMoved(over)]);
        desk.frame(vec![key(egui::Key::D, egui::Modifiers::COMMAND)]);
        assert_eq!(desk.file().pieces.len(), 3);
        desk.frame(vec![egui::Event::Copy]);
        desk.frame(vec![egui::Event::Paste("x".to_string())]);
        assert_eq!(desk.file().pieces.len(), 4);
        desk.frame(vec![key(egui::Key::Delete, egui::Modifiers::NONE)]);
        assert_eq!(desk.file().pieces.len(), 3);
    }
}
