#[cfg(test)]
mod tests {
    use crate::checks::file;
    use placement_core::{Filler, PlaceOptions, STARTING_POINTS, Setting, Shape, Space, sample_space};
    use std::sync::atomic::AtomicBool;

    const REPORT: PlaceOptions = PlaceOptions { report: true, over: None, cancel: None };

    #[test]
    fn filling_again_runs_only_what_changed_and_gives_the_same() {
        let mut file = file(STARTING_POINTS[3].1);
        let mut space = sample_space("Hills").unwrap();
        let mut filler = Filler::default();
        let mut fill = |file: &placement_core::PlacementFile, space: &Space, seed: u64, ran: usize| {
            let kept = filler.fill(file, space, seed, &REPORT).unwrap();
            assert_eq!(filler.ran, ran);
            assert_eq!(kept, file.place_with(space, seed, &REPORT));
        };
        fill(&file, &space, 1, 4);
        fill(&file, &space, 1, 0);
        file.rules[2].set("max", Setting::Number(20.0));
        fill(&file, &space, 1, 2);
        fill(&file, &space, 2, 4);
        fill(&file, &space, 1, 0);
        // a map only the last two read
        file.maps[1].set("range", Setting::Number(4.0));
        fill(&file, &space, 1, 3);
        file.rules[3].on = false;
        fill(&file, &space, 1, 0);
        file.rules[3].on = true;
        fill(&file, &space, 1, 1);
        file.rules.swap(1, 2);
        fill(&file, &space, 1, 3);
        file.rules.remove(0);
        fill(&file, &space, 1, 3);
        space.add_shape(Shape::new("river").point(30.0, 40.0, 3.0));
        fill(&file, &space, 1, 3);
        file.rules.clear();
        fill(&file, &space, 1, 0);
    }

    #[test]
    fn a_cancelled_fill_gives_nothing_and_harms_nothing() {
        let file = file(STARTING_POINTS[3].1);
        let space = sample_space("Hills").unwrap();
        let mut filler = Filler::default();
        let cancel = AtomicBool::new(true);
        assert!(
            filler
                .fill(&file, &space, 1, &PlaceOptions { cancel: Some(&cancel), ..REPORT })
                .is_none()
        );
        assert_eq!(filler.fill(&file, &space, 1, &REPORT).unwrap(), file.place_with(&space, 1, &REPORT));
    }
}
