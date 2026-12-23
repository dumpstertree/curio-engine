#[cfg(test)]
mod tests {
    use curio_core::{AxisCode, ButtonCode, Formation, InputCode, InputMapping, InputSchemes};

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
    fn each_player_gets_one_mapping_per_scheme() {
        let one = schemes().mappings_for(0);
        assert_eq!(one.len(), 2);
        assert_eq!(one[0].scheme, "walking");
        assert_eq!(one[0].mapping_button, vec![("forward".to_string(), ButtonCode::KeyW), ("jump".to_string(), ButtonCode::Space)]);
        assert_eq!(one[0].mapping_axis, vec![("cursor".to_string(), AxisCode::Cursor)]);
        assert!(one[0].unassigned.is_empty());
        assert_eq!(one[1].scheme, "menu");

        assert!(schemes().mappings_for(2).is_empty(), "there is no third player");
    }

    #[test]
    fn actions_without_a_key_are_listed() {
        let two = schemes().mappings_for(1);
        assert_eq!(two[0].mapping_button, vec![("forward".to_string(), ButtonCode::ArrowUp)]);
        assert_eq!(two[0].unassigned, vec!["jump", "cursor"]);
        assert_eq!(two[1].unassigned, vec!["select"], "a scheme the player has no keys for at all");
    }

    #[test]
    fn a_button_action_does_not_accept_an_axis() {
        let mut schemes = schemes();
        schemes.players[0].set_key("walking", "jump", Some(InputCode::Axis(AxisCode::Cursor)));
        let mapping = &schemes.mappings_for(0)[0];
        assert_eq!(mapping.unassigned, vec!["jump"]);
        assert_eq!(mapping.mapping_axis.len(), 1);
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

    #[test]
    fn a_formation_seats_the_players_in_order() {
        let empty = InputMapping::default;
        let split = Formation::template_local_splitscreen_2p_horizontal(empty(), empty()).with_schemes(&schemes());
        assert_eq!(split.seats[0].input[0].mapping_button[0].1, ButtonCode::KeyW);
        assert_eq!(split.seats[1].input[0].mapping_button[0].1, ButtonCode::ArrowUp);

        let single = Formation::template_local_single(empty()).with_schemes(&schemes());
        assert_eq!(single.seats[0].input.len(), 2);
        assert!(single.seats[1].input.is_empty(), "the host seat takes no input, even with a second player in the file");
    }
}
