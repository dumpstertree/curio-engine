#[cfg(test)]
mod tests {
    use curio_core::Project;
    use std::fs;
    use std::path::{Path, PathBuf};
    use tempfile::{tempdir, TempDir};

    const CARGO: &str = "[package]\nname = \"a-game\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[lib]\ncrate-type = [\"cdylib\", \"lib\"]\n[workspace]\n# curio_core\n";

    // canonical, as opened projects are
    fn folder(dir: &TempDir, name: &str) -> PathBuf {
        let path = dir.path().join(name);
        fs::create_dir_all(path.join("src")).unwrap();
        fs::write(path.join("Cargo.toml"), CARGO).unwrap();
        fs::write(path.join("src/lib.rs"), "").unwrap();
        path.canonicalize().unwrap()
    }

    fn path_of(project: &Project) -> &Path {
        Path::new(&project.project_path)
    }

    #[test]
    fn a_path_from_another_machine_falls_back_to_the_files_folder() {
        let dir = tempdir().unwrap();
        let game = folder(&dir, "game");
        for line in ["project_path: /home/nobody/game\n", ""] {
            fs::write(game.join("test.proj"), format!("name: Game\n{}build_args: [\"--release\"]\n", line)).unwrap();
            let project = Project::open(&game).unwrap();
            assert_eq!(path_of(&project), game);
            assert_eq!(project.name, "Game");
            assert_eq!(Project::open(&game.join("test.proj")).unwrap(), project, "the file and its folder open the same project");
        }
    }

    #[test]
    fn a_path_that_exists_is_followed() {
        let dir = tempdir().unwrap();
        let (game, elsewhere) = (folder(&dir, "game"), folder(&dir, "elsewhere"));
        fs::write(game.join("a.proj"), "name: Game\nproject_path: ../elsewhere\n").unwrap();
        assert_eq!(path_of(&Project::open(&game).unwrap()), elsewhere);
        fs::write(game.join("a.proj"), format!("name: Game\nproject_path: {}\n", elsewhere.display())).unwrap();
        assert_eq!(path_of(&Project::open(&game).unwrap()), elsewhere);
    }

    #[test]
    fn a_game_without_a_project_file_opens_by_its_cargo_toml() {
        let dir = tempdir().unwrap();
        let game = folder(&dir, "game");
        let project = Project::open(&game).unwrap();
        assert_eq!(project.name, "game");
        assert_eq!(project.build_args, vec!["--release"]);
        assert_eq!(Project::open(&game.join("Cargo.toml")).unwrap(), project, "its Cargo.toml opens the same project");

        fs::write(game.join("Cargo.toml"), "[package]\nname = \"tool\"\n").unwrap();
        assert!(Project::open(&game)
            .unwrap_err()
            .contains("not a Curio game"));
        assert!(Project::open(dir.path())
            .unwrap_err()
            .contains("not a project"));
        assert!(Project::open(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn a_broken_project_file_is_an_error() {
        let dir = tempdir().unwrap();
        let game = folder(&dir, "game");
        fs::write(game.join("a.proj"), "name: [").unwrap();
        assert!(Project::open(&game)
            .unwrap_err()
            .contains("not a project file"));
    }

    #[test]
    fn the_library_is_where_cargo_puts_it() {
        let dir = tempdir().unwrap();
        let game = folder(&dir, "game");
        let mut project = Project::open(&game).unwrap();
        let missing = project.library().unwrap_err();
        assert!(missing.contains("release") && missing.contains("a_game"), "{}", missing);
        project.build_args = vec!["--profile".to_string(), "dev".to_string()];
        assert!(project.library().unwrap_err().contains("debug"));

        fs::write(game.join("Cargo.toml"), CARGO.replace("\"cdylib\", ", "")).unwrap();
        assert!(project.library().unwrap_err().contains("crate-type"));
    }
}
