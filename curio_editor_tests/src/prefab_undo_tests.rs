#[cfg(test)]
mod tests {
    use crate::prefab_history::PrefabHistory;
    use crate::prefab_state::{GizmoDrag, GizmoDragKind, PrefabAction, PrefabState};
    use crate::prefab_types::Vec3;
    use std::fs;

    const COMP: &str = "\
name: Root
components:
- type: Transform3D
  fields:
  - 'position: (0,0,0)'
children:
- name: Barrel
  components:
  - type: Label
    fields:
    - 'text: \"5: five\"'
- name: Crate
";

    struct Editor {
        _dir: tempfile::TempDir,
        project: String,
        path: String,
        state: PrefabState,
    }

    impl Editor {
        fn open() -> Self {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir(dir.path().join("assets")).unwrap();
            let path = dir.path().join("assets/a.comp");
            fs::write(&path, COMP).unwrap();
            fs::write(dir.path().join("assets/b.comp"), "name: Other\n").unwrap();
            let mut editor = Self {
                project: dir.path().to_string_lossy().into(),
                path: path.to_string_lossy().into(),
                state: PrefabState::new(),
                _dir: dir,
            };
            editor.show("a.comp");
            editor
        }

        fn show(&mut self, name: &str) {
            let path = format!("{}/assets/{name}", self.project);
            self.state.ensure_loaded(&self.project, &path);
        }

        fn apply(&mut self, action: PrefabAction) {
            self.state.apply(action, &self.project);
        }

        fn set_x(&mut self, x: usize) {
            self.apply(PrefabAction::SetComponentField(vec![], 0, format!("position: ({x},0,0)")));
        }

        fn undo(&mut self) {
            self.state.undo(&self.project);
        }

        fn redo(&mut self) {
            self.state.redo(&self.project);
        }

        fn position(&self) -> String {
            self.state.raw.as_ref().unwrap().components[0].fields[0].clone()
        }

        fn children(&self) -> Vec<String> {
            let raw = self.state.raw.as_ref().unwrap();
            raw.children.iter().map(|c| c.name.clone()).collect()
        }

        /// What is on disk is what is shown.
        fn assert_saved(&self) {
            let file = crate::prefab_resolver::load_raw(&fs::read(&self.path).unwrap()).unwrap();
            assert_eq!(Some(&file), self.state.raw.as_ref());
        }
    }

    #[test]
    fn a_deleted_object_comes_back_selected_and_saved() {
        let mut editor = Editor::open();
        let before = editor.state.raw.clone();
        editor.apply(PrefabAction::Select(Some(vec![0])));
        assert!(!editor.state.can_undo(), "selecting is not a step");
        editor.apply(PrefabAction::RemoveChild(vec![0]));
        assert_eq!(editor.children(), ["Crate"]);

        editor.undo();
        assert_eq!(editor.state.raw, before);
        assert_eq!(editor.state.selected_path, Some(vec![0]));
        assert_eq!(editor.state.resolved.as_ref().unwrap().children.len(), 2);
        editor.assert_saved();

        editor.redo();
        assert_eq!(editor.children(), ["Crate"]);
        assert_eq!(editor.state.selected_path, None);
        editor.assert_saved();
        assert!(!editor.state.can_redo());
    }

    #[test]
    fn an_edit_after_an_undo_drops_what_could_be_redone() {
        let mut editor = Editor::open();
        editor.apply(PrefabAction::AddChild(vec![]));
        editor.undo();
        assert!(editor.state.can_redo());
        editor.set_x(1);
        assert!(!editor.state.can_redo());
        editor.redo();
        assert_eq!(editor.children(), ["Barrel", "Crate"]);
    }

    #[test]
    fn a_dragged_field_is_one_step() {
        let mut editor = Editor::open();
        for x in 1..20 {
            editor.set_x(x);
        }
        assert!(!editor.state.can_undo(), "not while the pointer is down");
        editor.state.end_drag();
        editor.set_x(50);
        editor.state.end_drag();

        editor.undo();
        assert_eq!(editor.position(), "position: (19,0,0)");
        editor.undo();
        assert_eq!(editor.position(), "position: (0,0,0)");
        assert!(!editor.state.can_undo());
    }

    #[test]
    fn what_one_frame_asks_for_is_one_step() {
        let mut editor = Editor::open();
        let actions = vec![PrefabAction::AddComponentWithFields(vec![1], "Transform3D".into(), vec!["position: (0,0,0)".into()]), PrefabAction::SetComponentField(vec![1], 0, "position: (3,0,0)".into())];
        editor.state.apply_all(actions, &editor.project);
        editor.state.end_drag();
        editor.undo();
        assert!(editor.state.raw.as_ref().unwrap().children[1]
            .components
            .is_empty());
        assert!(!editor.state.can_undo());
    }

    #[test]
    fn an_edit_that_changes_nothing_is_no_step_and_no_save() {
        let mut editor = Editor::open();
        editor.set_x(0);
        editor.state.end_drag();
        assert!(!editor.state.can_undo());
        assert_eq!(fs::read_to_string(&editor.path).unwrap(), COMP);
    }

    #[test]
    fn each_file_keeps_its_own_steps() {
        let mut editor = Editor::open();
        editor.apply(PrefabAction::RemoveChild(vec![0]));
        editor.show("b.comp");
        assert!(!editor.state.can_undo());
        editor.undo();
        assert_eq!(editor.state.raw.as_ref().unwrap().name, "Other");

        editor.show("a.comp");
        editor.undo();
        assert_eq!(editor.children(), ["Barrel", "Crate"]);
        editor.assert_saved();
    }

    #[test]
    fn a_file_something_else_changed_starts_over() {
        let mut editor = Editor::open();
        editor.apply(PrefabAction::RemoveChild(vec![0]));
        editor.state.reload(&editor.project);
        assert!(editor.state.can_undo(), "the file is as the editor left it");

        fs::write(&editor.path, "name: Pulled\n").unwrap();
        editor.state.reload(&editor.project);
        assert!(!editor.state.can_undo());
        editor.undo();
        assert_eq!(fs::read_to_string(&editor.path).unwrap(), "name: Pulled\n");
    }

    #[test]
    fn a_file_that_fails_to_load_is_not_written_over() {
        let mut editor = Editor::open();
        editor.set_x(1);
        editor.state.end_drag();
        fs::write(&editor.path, "children: 3\n").unwrap();
        editor.state.reload(&editor.project);
        assert!(editor.state.load_error.is_some());
        editor.undo();
        editor.set_x(2);
        assert_eq!(fs::read_to_string(&editor.path).unwrap(), "children: 3\n");
    }

    #[test]
    fn nothing_is_undone_while_the_gizmo_is_dragged() {
        let mut editor = Editor::open();
        editor.apply(PrefabAction::RemoveChild(vec![0]));
        editor.state.gizmo_drag = Some(GizmoDrag {
            path: vec![],
            comp_index: 0,
            axis: 0,
            start_value: Vec3::default(),
            current_value: Vec3::default(),
            start_mouse: glam::Vec2::ZERO,
            kind: GizmoDragKind::Scale { screen_axis_dir: glam::Vec2::X },
        });
        editor.undo();
        assert_eq!(editor.children(), ["Crate"]);
    }

    #[test]
    fn the_oldest_steps_are_forgotten() {
        let mut editor = Editor::open();
        for x in 1..=PrefabHistory::MAX_STEPS + 5 {
            editor.set_x(x);
            editor.state.end_drag();
        }
        for _ in 0..PrefabHistory::MAX_STEPS + 5 {
            editor.undo();
        }
        assert_eq!(editor.position(), "position: (5,0,0)");
    }
}
