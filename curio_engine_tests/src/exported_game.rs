#[cfg(test)]
mod tests {
    use curio_engine::curio_cabinet::check_exported;
    use curio_engine::exported_game::ExportedGame;
    use tempfile::tempdir;

    const GAME: &str = "title: Hall Proto\nid: hall-proto\nwidth: 640\nheight: 360\n";

    #[test]
    fn a_folder_without_a_game_is_the_plain_player() {
        let dir = tempdir().unwrap();
        assert!(ExportedGame::read(dir.path()).is_none());
        std::fs::write(dir.path().join(ExportedGame::FILE), "title: [").unwrap();
        assert!(ExportedGame::read(dir.path()).unwrap().is_err());
    }

    #[test]
    fn a_broken_library_is_reported() {
        let dir = tempdir().unwrap();
        std::fs::write(dir.path().join(ExportedGame::FILE), GAME).unwrap();
        let game = ExportedGame::read(dir.path()).unwrap().unwrap();
        assert_eq!((game.title.as_str(), game.width, game.height), ("Hall Proto", 640, 360));
        assert!(check_exported(&game).is_err());
        std::fs::write(game.library(), "not a library").unwrap();
        assert!(check_exported(&game).is_err());
    }

    /// Entering changes the whole process, so each game enters in one of its own: this test again, told where the game is.
    #[cfg(target_os = "linux")]
    #[test]
    fn games_read_their_own_assets_and_share_their_saves() {
        const FOLDER: &str = "CURIO_TEST_GAME";
        if let Ok(folder) = std::env::var(FOLDER) {
            let game = ExportedGame::read(folder.as_ref()).unwrap().unwrap();
            game.enter().unwrap();
            // both are in here at once
            std::thread::sleep(std::time::Duration::from_millis(300));
            let name = std::fs::read_to_string("assets/name.txt").unwrap();
            std::fs::write(format!("save-{name}"), "").unwrap();
            return;
        }
        let home = tempdir().unwrap();
        let games = ["a", "b"].map(|name| {
            let dir = tempdir().unwrap();
            std::fs::create_dir(dir.path().join("assets")).unwrap();
            std::fs::write(dir.path().join("assets/name.txt"), name).unwrap();
            std::fs::write(dir.path().join(ExportedGame::FILE), GAME).unwrap();
            dir
        });
        let children = games.each_ref().map(|dir| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "exported_game::tests::games_read_their_own_assets_and_share_their_saves"])
                .env(FOLDER, dir.path())
                .env("HOME", home.path())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        });
        for child in children {
            let output = child.wait_with_output().unwrap();
            assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
        }
        let saves = home.path().join(".local/share/curio/save/hall-proto");
        assert!(saves.join("save-a").is_file() && saves.join("save-b").is_file());
    }
}
