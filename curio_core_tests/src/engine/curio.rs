#[cfg(test)]
mod tests {
    use crate::engine::services::ensure_services;
    use curio_core::{Commands, Curio, CurioCommon, Formation, Ledger, Nerve, PluginCommon, ProfileSample};

    /// Asks for a tick from `update` and reports a fixed breakdown of it.
    struct TickingPlugin;

    impl PluginCommon for TickingPlugin {
        fn name(&self) -> String {
            "Ticking".to_string()
        }
        fn update(&mut self, _: &mut Vec<Ledger>, _: &mut Vec<Nerve>) -> Vec<Commands> {
            vec![Commands::Tick]
        }
        fn drain_profile(&mut self) -> Vec<ProfileSample> {
            vec![ProfileSample::new("move_player", 3.0)]
        }
    }

    struct QuietPlugin;

    impl PluginCommon for QuietPlugin {
        fn name(&self) -> String {
            "Quiet".to_string()
        }
    }

    fn curio() -> Curio {
        ensure_services();
        Curio::create()
            .formation(Formation::custom(vec![]))
            .plugin(Box::new(TickingPlugin))
            .plugin(Box::new(QuietPlugin))
            .imbue()
    }

    fn find<'a>(samples: &'a [ProfileSample], name: &str) -> &'a ProfileSample {
        samples
            .iter()
            .find(|x| x.name == name)
            .unwrap_or_else(|| panic!("no '{}' sample in {:?}", name, samples))
    }

    #[test]
    fn profile_is_empty_before_the_first_update() {
        let curio = curio();
        assert!(curio.profile().samples.is_empty());
        assert_eq!(curio.profile().frame, 0);
    }

    #[test]
    fn update_profiles_each_plugin_per_phase() {
        let mut curio = curio();
        curio.update();
        let profile = curio.profile();

        assert_eq!(profile.frame, 1);
        let update = find(&profile.samples, "update");
        let tick = find(&profile.samples, "tick");
        find(&update.children, "Ticking");
        find(&update.children, "Quiet");
        find(&tick.children, "Quiet");
        assert_eq!(profile.total_micros, update.micros + tick.micros);
    }

    #[test]
    fn plugin_breakdown_is_shown_under_the_plugin() {
        let mut curio = curio();
        curio.update();
        let profile = curio.profile();

        let ticking = find(&find(&profile.samples, "tick").children, "Ticking");
        assert_eq!(ticking.children, vec![ProfileSample::new("move_player", 3.0)]);
    }

    #[test]
    fn each_update_starts_a_new_frame() {
        let mut curio = curio();
        curio.update();
        curio.update();
        let profile = curio.profile();

        assert_eq!(profile.frame, 2);
        let ticking = find(&find(&profile.samples, "tick").children, "Ticking");
        // only this frame's breakdown, not the sum of both frames
        assert_eq!(ticking.children[0].micros, 3.0);
    }
}
