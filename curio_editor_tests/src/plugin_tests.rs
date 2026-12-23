#[cfg(test)]
mod tests {
    use crate::plugins::build::{build, egui_build, find_difference};
    use crate::plugins::{PluginHost, PluginList};
    use curio_editor_api::{Asset, EGUI_BUILD, Guarded, egui};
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
        PluginHost::new(&project.to_string_lossy(), &project.join("home/trusted.yaml"))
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
        assert_eq!(host.names(), ["Shout"], "{:?}", host.failed);
        assert_eq!(host.failed.len(), 1, "{:?}", host.failed);
        assert_eq!(host.failed[0].0, "missing");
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
        assert!(
            build(&plugin)
                .unwrap_err()
                .contains("does not depend on curio_editor_api")
        );
    }
}
