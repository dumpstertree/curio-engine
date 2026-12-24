#[cfg(test)]
mod tests {
    use crate::plugins::build::{build, egui_build, find_difference};
    use crate::plugins::{PluginHost, PluginList, PluginState};
    use crate::prefab_types::PrefabGameObjectRaw;
    use crate::scene::{asset_object, composition_objects};
    use curio_editor_api::{egui, Asset, Guarded, EGUI_BUILD};
    use glam::Vec3;
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    fn workspace() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    /// A project that lists `plugins`, whose folder "plugin" is the test plugin.
    fn project(plugins: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("game.proj"), format!("name: Game\neditor_plugins: {plugins}\n")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(workspace().join("curio_editor_tests/test_plugin"), dir.path().join("plugin")).unwrap();
        dir
    }

    fn host(project: &Path) -> PluginHost {
        PluginHost::new(&project.to_string_lossy(), Some(project.join("engine")), &project.join("home"), None)
    }

    fn wait(host: &mut PluginHost) {
        for _ in 0..6000 {
            if host.tick() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("the plugins were not built");
    }

    fn show(editor: &mut dyn Guarded, text: &mut String) -> Result<(), String> {
        let ctx = egui::Context::default();
        let mut result = Ok(());
        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut asset = Asset {
                        path: Path::new("a.shout"),
                        project: Path::new("."),
                        text,
                        view: None,
                    };
                    let now = editor.show(ui, &mut asset);
                    // the editor goes on drawing after a panic
                    ui.label("after");
                    result = std::mem::replace(&mut result, Ok(())).and(now);
                });
            });
        }
        result
    }

    /// `EGUI_BUILD` is what every plugin is held against, so it has to be how the editor itself is built.
    #[test]
    fn the_egui_the_editor_is_built_with_is_the_listed_one() {
        let editor = egui_build(&workspace().join("curio_editor")).unwrap();
        assert_eq!(editor.len(), EGUI_BUILD.len(), "{editor:?}");
        assert_eq!(find_difference(EGUI_BUILD, &editor), None);
    }

    #[test]
    fn a_plugin_with_another_egui_is_refused() {
        let build = |package: &str, features: &str| vec![(package.to_string(), features.to_string())];
        let editor = [("egui v1.0.0", "a,b")];
        assert_eq!(find_difference(&editor, &build("egui v1.0.0", "a,b")), None);
        for (package, features) in [("egui v1.0.0", "a,b,c"), ("egui v1.0.1", "a,b")] {
            let difference = find_difference(&editor, &build(package, features)).unwrap();
            assert!(difference.contains(package) && difference.contains("egui v1.0.0 (a,b)"), "{difference}");
        }
        assert!(find_difference(&editor, &[]).is_some());
    }

    #[test]
    fn plugins_are_folders_inside_the_project() {
        let list = |plugins: &str| PluginList::read(project(plugins).path());
        assert_eq!(list("[plugin, tools/other]").unwrap().editor_plugins, ["plugin", "tools/other"]);
        for outside in ["[../plugin]", "[/plugin]", "[\"\"]", "[a/../../b]"] {
            assert!(list(outside).is_err(), "{outside}");
        }
        let none = tempfile::tempdir().unwrap();
        assert_eq!(PluginList::read(none.path()).unwrap(), PluginList::default());
    }

    #[test]
    #[cfg(unix)]
    fn plugins_run_only_once_the_user_agreed_and_survive_their_own_panics() {
        let project = project("[plugin, missing]");
        let mut host = host(project.path());
        assert!(host.needs_permission());
        assert!(!host.tick() && !host.is_building(), "nothing is built before that");
        host.reload();
        assert!(!host.is_building());
        host.allow();
        wait(&mut host);
        assert_eq!(host.names(), ["Shout"], "{:?}", host.failed());
        assert_eq!(host.failed().len(), 1, "{:?}", host.failed());
        assert_eq!(host.failed()[0].0, "missing");
        assert_eq!(host.extensions(), [".shout", ".loud"]);
        assert!(host.asset_editor(".card").is_none() && host.asset_editor("").is_none());

        let editor = host.asset_editor(".loud").unwrap();
        let mut text = "hey".to_string();
        show(editor, &mut text).unwrap();
        assert_eq!(text, "HEY");
        let error = show(editor, &mut "panic".to_string()).unwrap_err();
        assert!(error.starts_with("on frame"), "{error}");
        show(editor, &mut text).unwrap();

        // the answer is kept, and loading again gives a plugin that works
        let mut again = self::host(project.path());
        assert!(!again.needs_permission());
        wait(&mut again);
        again.reload();
        assert_eq!(again.names(), ["Shout"], "the old one stays until the new one is there");
        wait(&mut again);
        show(again.asset_editor("shout").unwrap(), &mut text).unwrap();
    }

    /// A project without plugins of its own, and an engine whose only one is the test plugin.
    #[cfg(unix)]
    fn project_with_engine() -> tempfile::TempDir {
        let dir = project("[]");
        let systems = dir.path().join("engine/optional_systems");
        fs::create_dir_all(systems.join("shout")).unwrap();
        fs::create_dir_all(systems.join("empty_editor")).unwrap();
        std::os::unix::fs::symlink(workspace().join("curio_editor_tests/test_plugin"), systems.join("shout_editor")).unwrap();
        dir
    }

    #[test]
    #[cfg(unix)]
    fn the_engines_plugins_can_be_switched_off_and_on() {
        let project = project_with_engine();
        let mut host = self::host(project.path());
        assert!(!host.needs_permission(), "the engine is trusted already");
        assert_eq!(host.plugins.len(), 1);
        assert_eq!((host.plugins[0].name.as_str(), host.plugins[0].title.as_str()), ("shout_editor", "Shouting"));
        assert_eq!(host.plugins[0].description, "Edits .shout files");
        wait(&mut host);
        assert_eq!(host.plugins[0].state, PluginState::Loaded);

        host.set_on(0, false);
        assert_eq!(host.plugins[0].state, PluginState::Off);
        assert!(host.names().is_empty() && host.extensions().is_empty() && host.preview(".card").is_none());
        assert!(!host.tick() && !host.is_building());

        // it stays off when the project is opened again, and only in this project
        let mut again = self::host(project.path());
        assert_eq!(again.plugins[0].state, PluginState::Off);
        again.reload();
        assert_eq!(again.plugins[0].state, PluginState::Off);
        let other = PluginHost::new("/elsewhere", Some(project.path().join("engine")), &project.path().join("home"), None);
        assert_eq!(other.plugins[0].state, PluginState::Waiting);

        again.set_on(0, true);
        wait(&mut again);
        assert_eq!(again.names(), ["Shout"]);
        assert_eq!(self::host(project.path()).plugins[0].state, PluginState::Waiting);
    }

    #[test]
    #[cfg(unix)]
    fn a_plugin_switched_off_while_it_is_built_stays_off() {
        let project = project_with_engine();
        let mut host = self::host(project.path());
        host.tick();
        assert_eq!(host.plugins[0].state, PluginState::Building);
        host.set_on(0, false);
        wait(&mut host);
        assert_eq!(host.plugins[0].state, PluginState::Off);
        assert!(host.names().is_empty());
    }

    #[test]
    #[cfg(unix)]
    fn a_plugin_draws_its_facets_and_one_broken_object_does_not_hide_the_rest() {
        let project = project_with_engine();
        let mut host = self::host(project.path());
        wait(&mut host);
        let root: PrefabGameObjectRaw = serde_yaml::from_str(
            "name: Root\nchildren:\n\
             - {name: Near, components: [{type: Transform3D, fields: ['position: (0,0,2)']}, {type: Card, fields: ['size: 1', 'spin: true']}]}\n\
             - {name: Bad, components: [{type: Transform3D, fields: []}, {type: Card, fields: ['size: big']}]}\n\
             - {name: Far, components: [{type: Transform3D, fields: ['position: (0,0,5)']}, {type: Card, fields: ['size: 4']}, {type: Other, fields: []}]}\n",
        )
        .unwrap();
        for _ in 0..2 {
            let scene = host.draw(composition_objects(&root), 0.5, None);
            assert_eq!(scene.meshes.len(), 2);
            assert_eq!(scene.meshes[0].tint, [0.5; 4], "the time it was asked for");
            assert!(scene.moving);
            assert_eq!(scene.facets, ["Card"]);
            assert_eq!(scene.errors.len(), 1, "{:?}", scene.errors);
            assert!(scene.errors[0].starts_with("Shout could not draw Bad: "), "{:?}", scene.errors);
            assert_eq!(scene.pick(Vec3::ZERO, Vec3::Z), Some(vec![0]));
            assert_eq!(scene.pick(Vec3::new(1.5, 0.0, 0.0), Vec3::Z), Some(vec![2]));
        }

        let preview = host.preview(".Card").unwrap();
        let card = asset_object(&preview, "assets/a.card");
        let description = host.describe(&card, None);
        assert_eq!((description.title.as_str(), description.facts.as_slice()), ("Card", &[("size".to_string(), "2".to_string())][..]));
        assert_eq!(description.choices, [("suit".to_string(), vec!["hearts".to_string(), "spades".to_string()])]);
        let mut broken = card.clone();
        broken.fields = vec![("size".into(), "big".into())];
        assert_eq!(host.describe(&broken, None), Default::default());
        broken.facet = "Other".into();
        assert_eq!(host.describe(&broken, None), Default::default());

        let scene = host.draw(vec![asset_object(&preview, "assets/a.card")], 0.0, None);
        assert_eq!(scene.bounds(), Some((Vec3::new(-1.0, -1.0, 0.0), Vec3::new(1.0, 1.0, 0.0))));
        assert!(!scene.moving);
    }

    #[test]
    fn a_plugin_that_does_not_compile_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let plugin: PathBuf = dir.path().join("broken");
        fs::create_dir_all(plugin.join("src")).unwrap();
        fs::write(plugin.join("Cargo.toml"), "[package]\nname = \"broken\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n").unwrap();
        fs::write(plugin.join("src/lib.rs"), "fn a() -> u32 { \"text\" }").unwrap();
        let error = build(&plugin).unwrap_err();
        assert!(error.starts_with("error") && error.contains("mismatched types"), "{error}");
        fs::write(plugin.join("src/lib.rs"), "").unwrap();
        assert!(build(&plugin)
            .unwrap_err()
            .contains("does not depend on curio_editor_api"));
    }
}
