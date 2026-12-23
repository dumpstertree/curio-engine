#[cfg(test)]
mod tests {
    use curio_core::{AxisCode, ButtonCode, ButtonPressed, CurioNetwork, CurioNetworkParticipant, Formation, InputMapping, InputSchemes, Ledger, NetworkModes, PluginCommon, Vector2, Vector3};
    use input::{SysRecordInput, SystemComponentDefaultInput};

    #[test]
    fn unmapped_actions_are_quiet() {
        let input = SysRecordInput::default();
        assert!(!input.is_down("jump"));
        assert!(!input.is_pressed("jump"));
        assert!(!input.is_released("jump"));
        assert_eq!(input.axis("move"), Vector2::zero());
        assert!(input.first_mapped().is_none());
    }

    #[test]
    fn schemes_are_read_by_name_and_all_live_at_once() {
        let file = "
schemes: [{ name: walking, buttons: [forward] }, { name: menu, buttons: [select], axes: [point] }]
players: [{ name: Player 1, keys: { walking: { forward: KeyE }, menu: { select: KeyE, point: Cursor } } }]
";
        let formation = Formation::template_local_single(InputMapping::default()).with_schemes(&InputSchemes::parse(file).unwrap());
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers = vec![Ledger::new(network.clone()), Ledger::new(network)];
        let mut plugin = SystemComponentDefaultInput::new();
        plugin.set_formation(&mut ledgers, &formation);
        plugin.input_button(&mut ledgers, ButtonCode::KeyE, ButtonPressed::Down);
        plugin.input_axis(&mut ledgers, AxisCode::Cursor, Vector3::new(3.0, 4.0, 0.0));
        plugin.tick(&mut ledgers, &mut Vec::new());

        let input = ledgers[0].read::<SysRecordInput>();
        assert!(input.scheme("walking").is_down("forward"));
        assert!(input.scheme("menu").is_pressed("select"));
        assert_eq!(input.scheme("menu").axis("point"), Vector2::new(3.0, 4.0));
        assert!(!input.scheme("menu").is_down("forward"), "another scheme's action");
        assert!(!input.scheme("typo").is_down("select"), "no such scheme");
        assert!(input.is_down("forward"), "without a name the first scheme answers, as before");
        assert!(ledgers[1].read::<SysRecordInput>().mapped.is_empty(), "the host seat has no player");
    }
}
