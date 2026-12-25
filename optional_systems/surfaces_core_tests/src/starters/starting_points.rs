#[cfg(test)]
mod tests {
    use crate::checks::{file, floor, only_floor};
    use surfaces_core::{Look, STARTING_POINTS, Surface, SurfaceOptions};

    #[test]
    fn every_starting_point_is_sound_and_unlike_the_others() {
        let names: Vec<&str> = STARTING_POINTS.iter().map(|x| x.0).collect();
        assert_eq!(names, ["Slabs", "Chequered tiles", "Cobbles", "Bricks", "Planks", "Metal plates", "Bare earth", "Ageing only"]);
        let mut seen = vec![];
        for (name, text) in STARTING_POINTS {
            let file = file(text);
            assert_eq!(file.text("name"), *name);
            let picture = only_floor(&Surface::new(&file, &floor(4.0), &SurfaceOptions::default()), Look::Real);
            assert!(!seen.contains(&picture));
            seen.push(picture);
        }
    }
}
