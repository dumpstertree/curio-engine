#[cfg(test)]
mod tests {
    use curio_core::ProfileSample;
    use std::time::Instant;

    #[test]
    fn add_child_sums_children_with_the_same_name() {
        let mut parent = ProfileSample::new("tick", 0.0);
        parent.add_child(ProfileSample::new("move_player", 10.0));
        parent.add_child(ProfileSample::new("spawn", 4.0));
        parent.add_child(ProfileSample::new("move_player", 5.0));

        assert_eq!(parent.children.len(), 2);
        assert_eq!(parent.children[0].name, "move_player");
        assert_eq!(parent.children[0].micros, 15.0);
        assert_eq!(parent.children[1].micros, 4.0);
    }

    #[test]
    fn add_child_merges_breakdowns_recursively() {
        let mut first = ProfileSample::new("Gameplay", 10.0);
        first.add_child(ProfileSample::new("move_player", 6.0));
        let mut second = ProfileSample::new("Gameplay", 20.0);
        second.add_child(ProfileSample::new("move_player", 1.0));
        second.add_child(ProfileSample::new("ui", 2.0));

        let mut tick = ProfileSample::default();
        tick.add_child(first);
        tick.add_child(second);

        let gameplay = &tick.children[0];
        assert_eq!(tick.children.len(), 1);
        assert_eq!(gameplay.micros, 30.0);
        assert_eq!(gameplay.children.len(), 2);
        assert_eq!(gameplay.children[0].micros, 7.0);
        assert_eq!(gameplay.children[1].name, "ui");
    }

    #[test]
    fn scale_applies_to_the_whole_breakdown() {
        let mut sample = ProfileSample::new("tick", 8.0);
        sample.add_child(ProfileSample::new("a", 4.0));
        sample.children[0].add_child(ProfileSample::new("b", 2.0));

        sample.scale(0.5);

        assert_eq!(sample.micros, 4.0);
        assert_eq!(sample.children[0].micros, 2.0);
        assert_eq!(sample.children[0].children[0].micros, 1.0);
    }

    #[test]
    fn since_measures_elapsed_time() {
        let start = Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(2));
        let sample = ProfileSample::since("sleep", start);

        assert_eq!(sample.name, "sleep");
        assert!(sample.micros >= 2_000.0, "slept 2 ms but measured {} us", sample.micros);
    }
}
