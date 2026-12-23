#[cfg(test)]
mod tests {
    use crate::input_schemes::{InputCode, InputSchemes};
    use curio_core::{AxisCode, ButtonCode};

    const FILE: &str = "
schemes:
  - name: walking
    buttons: [forward, jump]
    axes: [cursor]
  - name: menu
    buttons: [select]
players:
  - name: Player 1
    keys:
      walking: { forward: KeyW, jump: Space, cursor: Cursor }
      menu: { select: KeyE }
  - name: Player 2
    keys:
      walking: { forward: ArrowUp }
";

    fn schemes() -> InputSchemes {
        InputSchemes::parse(FILE).expect("the file is valid")
    }

    #[test]
    fn keys_are_read_by_scheme_and_action() {
        let schemes = schemes();
        assert_eq!(schemes.players[0].key("walking", "jump"), Some(InputCode::Button(ButtonCode::Space)));
        assert_eq!(schemes.players[0].key("walking", "cursor"), Some(InputCode::Axis(AxisCode::Cursor)));
        assert_eq!(schemes.players[1].key("menu", "select"), None, "a scheme the player has no keys for at all");
    }

    #[test]
    fn the_file_survives_a_round_trip() {
        let text = schemes().to_text().unwrap();
        assert_eq!(InputSchemes::parse(&text).unwrap(), schemes());
        assert_eq!(InputSchemes::parse("").unwrap(), InputSchemes::default());
    }

    #[test]
    fn mistakes_in_the_file_are_errors() {
        for broken in [
            "schemes: [{ name: a }, { name: a }]",
            "schemes: [{ name: a, buttons: [x], axes: [x] }]",
            "players: [{ name: a }, { name: a }]",
            "players: [{ name: a, keys: { menu: { select: KeyBanana } } }]",
            "shcemes: []",
        ] {
            assert!(InputSchemes::parse(broken).is_err(), "{}", broken);
        }
    }

    #[test]
    fn renaming_keeps_every_players_keys() {
        let mut schemes = schemes();
        assert!(schemes.rename_scheme("walking", "roaming"));
        assert!(schemes.rename_action("roaming", "forward", "ahead"));
        assert_eq!(schemes.players[0].key("roaming", "ahead"), Some(InputCode::Button(ButtonCode::KeyW)));
        assert_eq!(schemes.players[1].key("roaming", "ahead"), Some(InputCode::Button(ButtonCode::ArrowUp)));
        assert_eq!(schemes.players[0].key("walking", "forward"), None);

        let before = schemes.clone();
        assert!(!schemes.rename_scheme("roaming", "menu"), "taken");
        assert!(!schemes.rename_scheme("roaming", ""));
        assert!(!schemes.rename_action("roaming", "ahead", "cursor"), "taken by an axis");
        assert_eq!(schemes, before, "a refused rename changes nothing");
    }

    #[test]
    fn removing_takes_the_keys_along() {
        let mut schemes = schemes();
        schemes.remove_action("walking", "jump");
        assert_eq!(schemes.players[0].key("walking", "jump"), None);
        assert!(!schemes.schemes[0].has("jump"));
        schemes.remove_scheme("walking");
        assert_eq!(schemes.schemes.len(), 1);
        assert!(!schemes.players[0].keys.contains_key("walking"));
    }

    #[test]
    fn uses_finds_shared_keys_within_one_scheme() {
        let mut schemes = schemes();
        let key = InputCode::Button(ButtonCode::KeyW);
        schemes.players[1].set_key("walking", "jump", Some(key));
        schemes.players[1].set_key("menu", "select", Some(key));
        assert_eq!(schemes.uses("walking", key), vec![(0, "forward"), (1, "jump")]);
    }
}
