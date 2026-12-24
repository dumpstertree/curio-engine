#[cfg(test)]
mod tests {
    use crate::export::linux::{write_app_image, AppDir, SharedLibraries};
    use crate::export::{icon, own_platform, platforms, ExportEvent, ExportSettings, ExportState, Exported, GameFiles, Job};
    use crate::new_project::NewProject;
    use backhand::{FilesystemReader, InnerNode};
    use curio_core::Project;
    use std::io::Read;
    use std::path::Path;
    use std::sync::{atomic::AtomicBool, mpsc, Arc};
    use tempfile::tempdir;

    const PROJ: &str = "name: \"Hall\"\nbuild_args:\n    - \"--release\"\n# how it leaves the house\nexport:\n  title: Old\n  version: 0.0.1\n# read by the editor\neditor_plugins:\n- \"cards\"\n";

    fn project(folder: &Path, text: &str) -> Project {
        std::fs::write(folder.join("hall.proj"), text).unwrap();
        Project {
            name: "Hall".to_string(),
            project_path: folder.to_string_lossy().to_string(),
            build_args: vec!["--release".to_string()],
        }
    }

    fn settings() -> ExportSettings {
        ExportSettings {
            title: "Hall Proto".to_string(),
            ..ExportSettings::default()
        }
    }

    // ── settings ─────────────────────────────────────────────────────────────

    #[test]
    fn settings_change_only_their_part_of_the_project_file() {
        let dir = tempdir().unwrap();
        let project = project(dir.path(), PROJ);
        let mut settings = ExportSettings::read(&project).unwrap();
        assert_eq!((settings.title.as_str(), settings.version.as_str(), settings.width), ("Old", "0.0.1", 1920));

        settings.title = "New: one".to_string();
        settings.leave_out = vec!["raw".to_string()];
        settings.save(&project).unwrap();
        settings.save(&project).unwrap();
        assert_eq!(ExportSettings::read(&project).unwrap(), settings);

        let text = std::fs::read_to_string(dir.path().join("hall.proj")).unwrap();
        let (before, after) = (&PROJ[..PROJ.find("export:").unwrap()], &PROJ[PROJ.find("# read").unwrap()..]);
        assert!(text.starts_with(before) && text.ends_with(after), "{text}");
        assert_eq!(text.matches("export:").count(), 1);
    }

    #[test]
    fn a_project_without_settings_gets_them_at_the_end() {
        let dir = tempdir().unwrap();
        let project = project(dir.path(), "name: Hall\neditor_plugins:\n- \"cards\"");
        let settings = ExportSettings::read(&project).unwrap();
        assert_eq!(settings.title, "Hall");
        settings.save(&project).unwrap();
        let text = std::fs::read_to_string(dir.path().join("hall.proj")).unwrap();
        assert!(text.starts_with("name: Hall\neditor_plugins:\n- \"cards\"\nexport:\n"), "{text}");
    }

    #[test]
    fn settings_that_cannot_work_are_refused() {
        let dir = tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("assets/raw")).unwrap();
        let problem = |change: fn(&mut ExportSettings)| {
            let mut settings = settings();
            change(&mut settings);
            settings.problem(dir.path())
        };
        assert_eq!(problem(|_| {}), None);
        assert_eq!(problem(|x| x.leave_out = vec!["raw".to_string()]), None);
        for change in [
            (|x| x.title = " ".to_string()) as fn(&mut ExportSettings),
            |x| x.title = "a/b".to_string(),
            |x| x.title = "a\nExec=b".to_string(),
            |x| x.version = "1 0".to_string(),
            |x| x.width = 0,
            |x| x.icon = "gone.png".to_string(),
            |x| x.leave_out = vec!["gone".to_string()],
            |x| x.leave_out = vec!["../assets".to_string()],
        ] {
            assert!(problem(change).is_some());
        }
    }

    #[test]
    fn settings_of_another_editor_are_kept() {
        let dir = tempdir().unwrap();
        let project = project(dir.path(), "name: Hall\nexport:\n  title: Hall\n  windows:\n    signed: true\n");
        let mut settings = ExportSettings::read(&project).unwrap();
        settings.title = "New".to_string();
        settings.save(&project).unwrap();
        let text = std::fs::read_to_string(dir.path().join("hall.proj")).unwrap();
        assert!(text.contains("title: New") && text.contains("windows:\n    signed: true"), "{text}");
    }

    // ── platforms ────────────────────────────────────────────────────────────

    #[test]
    fn platforms_have_names_of_their_own_and_this_one_comes_first() {
        let ids: std::collections::HashSet<_> = platforms().iter().map(|x| x.id()).collect();
        assert_eq!(ids.len(), platforms().len());
        assert_eq!(ExportState::default().platform().id(), own_platform().id());
        #[cfg(target_os = "linux")]
        assert!(own_platform().id() == "linux" && own_platform().blocker().is_none());
    }

    #[test]
    fn a_platform_that_cannot_be_exported_to_says_so_before_anything_is_built() {
        for platform in platforms()
            .iter()
            .copied()
            .filter(|x| x.blocker().is_some())
        {
            let dir = tempdir().unwrap();
            let (events, received) = mpsc::channel();
            let job = Job {
                project: project(dir.path(), PROJ),
                settings: settings(),
                platform,
                events,
                cancelled: Arc::default(),
            };
            job.run();
            let said: Vec<_> = received.iter().collect();
            assert!(matches!(&said[..], [ExportEvent::Done(Err(e))] if Some(e) == platform.blocker().as_ref()));
            assert!(!dir.path().join("export").exists());
        }
    }

    #[test]
    fn the_window_opens_with_its_details_closed() {
        let dir = tempdir().unwrap();
        let project = project(dir.path(), PROJ);
        let mut state = ExportState::default();
        state.details_open = true;
        state.open(&project);
        assert!(state.window_open && !state.details_open);
    }

    #[test]
    fn leave_out_is_typed_as_a_list() {
        let mut state = ExportState::default();
        state.leave_out = "raw/, assets/mesh/old ,,".to_string();
        assert_eq!(state.typed().leave_out, ["raw", "mesh/old"]);
    }

    // ── parts ────────────────────────────────────────────────────────────────

    #[test]
    fn icons_become_square() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("wide.png");
        image::RgbaImage::from_pixel(40, 10, image::Rgba([255, 0, 0, 255]))
            .save(&file)
            .unwrap();
        for picture in [None, Some(file.as_path())] {
            let png = image::load_from_memory(&icon(picture).unwrap())
                .unwrap()
                .to_rgba8();
            assert_eq!(png.dimensions(), (256, 256));
            assert_eq!(png.get_pixel(0, 0).0[3], 0);
            assert_eq!(png.get_pixel(128, 128).0[3], 255);
        }
        let bad = dir.path().join("bad.png");
        std::fs::write(&bad, "no picture").unwrap();
        assert!(icon(Some(&bad)).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_game_brings_what_the_system_may_not_have() {
        let exe = std::env::current_exe().unwrap();
        let needed = SharedLibraries::of(&[&exe]).unwrap();
        assert!(needed.glibc.is_some_and(|x| x.starts_with("2.")));
        let names: Vec<String> = needed
            .files
            .iter()
            .map(|x| x.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert!(names.iter().any(|x| x.starts_with("libssl.so")), "{names:?}");
        assert!(!names.iter().any(|x| x.starts_with("libc.so")), "{names:?}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_app_image_holds_the_folder_after_its_runtime() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempdir().unwrap();
        let project = dir.path().join("project");
        std::fs::create_dir_all(project.join("assets/raw")).unwrap();
        std::fs::create_dir_all(project.join("assets/cards")).unwrap();
        for file in ["cards/a.card", "cards/a.card.meta", "raw/big.psd", "rules.txt", ".hidden"] {
            std::fs::write(project.join("assets").join(file), file).unwrap();
        }
        let exe = std::env::current_exe().unwrap();
        let settings = ExportSettings { leave_out: vec!["raw".to_string()], ..settings() };
        let game = GameFiles {
            id: "hall-proto".to_string(),
            settings: &settings,
            project: &project,
            player: exe.clone(),
            library: exe,
        };
        let app = AppDir::create(&dir.path().join("AppDir"), &game).unwrap();
        let file = dir.path().join("hall.AppImage");
        write_app_image(&app.folder, b"runtime", &file).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o755);

        let bytes = std::fs::read(&file).unwrap();
        assert!(bytes.starts_with(b"runtimehsqs"));
        let reader = FilesystemReader::from_reader_with_offset(std::io::Cursor::new(bytes), 7).unwrap();
        let mut found = vec![];
        for node in reader.files() {
            let path = node.fullpath.to_string_lossy().to_string();
            match &node.inner {
                InnerNode::File(content) => {
                    if path == "/usr/bin/assets/cards/a.card" {
                        let mut text = String::new();
                        reader
                            .file(content)
                            .reader()
                            .read_to_string(&mut text)
                            .unwrap();
                        assert_eq!(text, "cards/a.card");
                    }
                    if path == "/usr/bin/hall-proto" {
                        assert_eq!(node.header.permissions & 0o777, 0o755);
                    }
                }
                InnerNode::Symlink(link) => assert_eq!((path.as_str(), link.link.to_str()), ("/AppRun", Some("usr/bin/hall-proto"))),
                _ => {}
            }
            found.push(path);
        }
        for path in ["/AppRun", "/.DirIcon", "/hall-proto.png", "/hall-proto.desktop", "/usr/bin/game.yaml", "/usr/bin/assets/rules.txt"] {
            assert!(found.iter().any(|x| x == path), "{path} is not in {found:?}");
        }
        let assets: Vec<_> = found
            .iter()
            .filter(|x| x.starts_with("/usr/bin/assets/"))
            .collect();
        assert_eq!(assets.len(), 3, "{assets:?}");
    }

    // ── the whole export ─────────────────────────────────────────────────────

    fn export(project: Project, settings: ExportSettings, cancelled: bool) -> (Vec<String>, Result<Exported, String>) {
        let (events, received) = mpsc::channel();
        let job = Job {
            project,
            settings,
            platform: own_platform(),
            events,
            cancelled: Arc::new(AtomicBool::new(cancelled)),
        };
        job.run();
        let mut said = vec![];
        for event in received.iter() {
            match event {
                ExportEvent::Step(step) => said.push(step),
                ExportEvent::Message(message) => said.push(message.text),
                ExportEvent::Progress(_) => {}
                ExportEvent::Done(result) => return (said, result),
            }
        }
        panic!("the export did not say how it ended");
    }

    #[test]
    fn a_cancelled_export_leaves_nothing_behind() {
        let dir = tempdir().unwrap();
        let project = project(dir.path(), PROJ);
        let (said, result) = export(project, settings(), true);
        assert!(said.is_empty());
        assert_eq!(result.unwrap_err(), "Cancelled");
        assert!(!dir.path().join("export/.work").exists());
    }

    #[test]
    fn a_game_that_does_not_build_says_why() {
        let dir = tempdir().unwrap();
        let project = project(dir.path(), PROJ);
        let (said, result) = export(project, settings(), false);
        assert!(result.unwrap_err().starts_with("The game: "));
        assert!(said.iter().any(|x| x.contains("Cargo.toml")), "{said:?}");
    }

    /// Builds the starter game and the player, and may download the AppImage runtime. `CURIO_EXPORT_IN` keeps the result there.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "takes minutes and may use the network"]
    fn a_new_project_exports() {
        let dir = tempdir().unwrap();
        let location = std::env::var("CURIO_EXPORT_IN").unwrap_or(dir.path().to_string_lossy().to_string());
        let new = NewProject { name: "Export Me".to_string(), location };
        let folder = if new.folder().exists() { new.folder() } else { new.create().unwrap() };
        let project = Project::open(&folder).unwrap();
        let (said, result) = export(project, settings(), false);
        let exported = result.unwrap_or_else(|e| panic!("{e}\n{said:#?}"));
        println!("{exported:?}");
        assert!(exported
            .file
            .ends_with(format!("export/linux/Hall Proto-0.1.0-{}.AppImage", std::env::consts::ARCH)));
        let output = std::process::Command::new(&exported.file)
            .args(["--appimage-extract-and-run", "--curio-check"])
            .env("HOME", dir.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }
}
