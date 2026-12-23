#[cfg(test)]
mod tests {
    use crate::new_project::NewProject;
    use curio_core::{InputSchemes, Project};
    use std::path::Path;
    use tempfile::tempdir;

    fn named(name: &str, location: &Path) -> NewProject {
        NewProject {
            name: name.to_string(),
            location: location.to_string_lossy().to_string(),
        }
    }

    #[test]
    fn a_new_project_opens_with_everything_it_needs() {
        let dir = tempdir().unwrap();
        let folder = named(" My Game! ", dir.path()).create().expect("created");
        assert!(folder.ends_with("my-game"));

        let project = Project::open(&folder).expect("opens");
        assert_eq!(project.name, "My Game!");
        assert_eq!(Path::new(&project.project_path), folder);
        assert_eq!(project.build_args, vec!["--release"]);
        assert!(folder.join("assets").is_dir());

        for file in ["Cargo.toml", "src/lib.rs"] {
            let text = std::fs::read_to_string(folder.join(file)).unwrap();
            assert!(text.contains("\"my-game\"") && !text.contains("{{"), "{file}: {text}");
        }
        let input = std::fs::read_to_string(folder.join(InputSchemes::FILE_NAME)).unwrap();
        let schemes = InputSchemes::parse(&input).expect("the input file is valid");
        assert!(schemes.mappings_for(0)[0].unassigned.is_empty());
    }

    #[test]
    fn every_engine_crate_it_names_is_there() {
        let dir = tempdir().unwrap();
        let folder = named("game", dir.path()).create().unwrap();
        let manifest = std::fs::read_to_string(folder.join("Cargo.toml")).unwrap();
        let paths: Vec<&str> = manifest
            .lines()
            .filter_map(|line| line.split("path = \"").nth(1)?.split('"').next())
            .collect();
        assert!(paths.len() > 5);
        for path in paths {
            assert!(folder.join(path).join("Cargo.toml").is_file(), "{path}");
        }
    }

    #[test]
    fn names_and_places_that_cannot_work_are_refused() {
        let dir = tempdir().unwrap();
        for name in ["", "!!", "3d game", "input", "Curio Core", "test"] {
            assert!(named(name, dir.path()).problem().is_some(), "{name}");
        }
        assert!(named("game", Path::new("")).problem().is_some());
        assert!(named("game", Path::new("some/where")).problem().is_some());

        let game = named("game", dir.path());
        assert!(game.problem().is_none());
        std::fs::create_dir(dir.path().join("game")).unwrap();
        assert!(game.problem().is_none(), "an empty folder is fine");
        std::fs::write(dir.path().join("game/notes.txt"), "mine").unwrap();
        assert!(game.create().is_err(), "a folder with something in it is left alone");
        assert_eq!(std::fs::read_dir(dir.path().join("game")).unwrap().count(), 1);
    }
}
