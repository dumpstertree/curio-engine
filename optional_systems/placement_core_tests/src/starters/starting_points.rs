#[cfg(test)]
mod tests {
    use crate::checks::{file, report};
    use placement_core::{STARTING_POINTS, sample_space, sample_spaces};

    #[test]
    fn each_fills_the_space_it_opens_on_and_every_rule_places_something() {
        for (name, text) in STARTING_POINTS {
            let file = file(text);
            let space = sample_space(&file.space).unwrap_or_else(|| panic!("{name} opens on no sample"));
            for seed in 1..=6 {
                let placed = report(&file, &space, seed);
                assert!(placed.fixes.is_empty(), "{name}: {:?}", placed.fixes);
                for found in &placed.reports {
                    assert!(found.placed() > 0, "{name}: {} placed nothing with seed {seed}", found.rule);
                }
            }
        }
    }

    #[test]
    fn samples_are_sound() {
        for (name, space) in sample_spaces() {
            assert!(space.checked().1.is_empty(), "{name}");
            assert!(space.open.iter().any(|x| *x), "{name}");
        }
    }
}
