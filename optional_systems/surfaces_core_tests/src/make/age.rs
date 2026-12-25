#[cfg(test)]
mod tests {
    use crate::checks::{file, room};
    use surfaces_core::{LayerType, STARTING_POINTS, Surface, SurfaceAt, SurfaceOptions};

    #[test]
    fn growing_older_only_adds_wear() {
        let place = room(6.0, 3.0);
        for (name, text) in STARTING_POINTS {
            let file = file(text);
            let mut before: Vec<Option<SurfaceAt>> = vec![None; 900];
            for step in 0..=10 {
                let s = Surface::new(&file, &place, &SurfaceOptions { age: Some(step as f32 / 10.0), ..Default::default() });
                for (k, before) in before.iter_mut().enumerate() {
                    let (a, b) = ((k % 30) as f32 * 0.197, (k / 30) as f32);
                    let now = if k % 2 == 0 { s.floor_at([a, b * 0.197]) } else { s.face_at(k % 4, a, b * 0.099).unwrap() };
                    if let Some(old) = before {
                        // a piece that is gone stays gone, and one that stays is the same one
                        match (&old.piece, &now.piece) {
                            (None, Some(_)) => panic!("{name}: a piece came back"),
                            (Some(a), Some(b)) => assert_eq!((a.key, a.middle), (b.key, b.middle)),
                            _ => {}
                        }
                        assert!(now.broken >= old.broken, "{name}");
                        for (n, layer) in now.layers.iter().enumerate() {
                            // what was on a piece went with it
                            let kind = file.layers[n].kind().unwrap();
                            let went = old.piece.is_some() && now.piece.is_none() && kind != LayerType::Missing;
                            assert!(went || layer.amount >= old.layers[n].amount - 1e-5, "{name}: {} healed from {} to {} at {step}", layer.id, old.layers[n].amount, layer.amount);
                        }
                    }
                    *before = Some(now);
                }
            }
        }
    }

    #[test]
    fn newly_laid_there_is_none_and_a_ruin_has_plenty() {
        for (name, text) in STARTING_POINTS {
            let file = file(text);
            let worn = |age: f32| {
                let s = Surface::new(&file, &room(8.0, 3.0), &SurfaceOptions { age: Some(age), ..Default::default() });
                (0..400)
                    .flat_map(|k| {
                        s.floor_at([(k % 20) as f32 * 0.4, (k / 20) as f32 * 0.4])
                            .layers
                    })
                    .map(|x| x.amount)
                    .sum::<f32>()
            };
            let ages = [0.0, 0.3, 0.6, 1.0].map(worn);
            assert_eq!(ages[0], 0.0, "{name}");
            assert!(ages.windows(2).all(|x| x[1] > x[0]), "{name}: {ages:?}");
        }
    }

    #[test]
    fn a_layer_comes_at_the_age_its_curve_says_and_never_goes() {
        let file = file("layers: [{ id: a, type: stain, amount: 1, with_age: [[0.5, 0], [0.6, 1]] }]");
        let at = |age: f32| {
            Surface::new(&file, &room(2.0, 1.0), &SurfaceOptions { age: Some(age), ..Default::default() })
                .floor_at([1.0, 1.0])
                .amount("a")
        };
        assert_eq!((at(0.4), at(0.5)), (0.0, 0.0));
        assert!(at(0.6) > 0.9 && at(1.0) > 0.9);
        // a curve that falls is kept at its highest
        let (falls, _) = surfaces_core::SurfaceFile::read("layers: [{ id: a, type: stain, amount: 1, with_age: [[0, 0], [0.5, 1], [1, 0]] }]");
        let old = Surface::new(&falls, &room(2.0, 1.0), &SurfaceOptions { age: Some(1.0), ..Default::default() });
        assert!(old.floor_at([1.0, 1.0]).amount("a") > 0.9 && old.fixes.len() == 1);
    }
}
