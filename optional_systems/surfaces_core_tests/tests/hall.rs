//! A program of its own, so no other test runs beside it and takes the machine's cores.
use placement_core::Space;
use std::time::Instant;
use surfaces_core::{Place, Surface, SurfaceFile, SurfaceOptions};

fn design(name: &str) -> SurfaceFile {
    SurfaceFile::read(&std::fs::read_to_string(format!("{}/designs/{name}.surface", env!("CARGO_MANIFEST_DIR"))).unwrap()).0
}

// about 440 cells of 4 metres: rooms joined by passages
fn floor() -> Space {
    let mut space = Space::new(112, 112, 1.0);
    let cell = |u: i32, v: i32| {
        let (a, b) = (u.rem_euclid(7), v.rem_euclid(7));
        (a < 5 && b < 5) || (a == 2) || (b == 2)
    };
    space.open = (0..space.squares())
        .map(|i| cell((i % 112) as i32 / 4, (i / 112) as i32 / 4))
        .collect();
    let mut left = 440 * 16;
    for x in &mut space.open {
        if *x && left > 0 {
            left -= 1;
        } else {
            *x = false;
        }
    }
    space.maps.insert("wet".to_string(), vec![0.3; 112 * 112]);
    space
}

#[test]
fn a_hall_s_floor_and_walls_are_made_in_under_300_ms() {
    let space = floor();
    assert_eq!(space.open.iter().filter(|x| **x).count(), 440 * 16);
    let place = Place::of_space(space, 6.0);
    for name in ["crypt", "chapel", "prison", "throne", "sewer", "catacombs"] {
        let (floors, walls) = (design(&format!("{name}_floor")), design(&format!("{name}_walls")));
        let mut best = f32::MAX;
        let mut texels = 0;
        // the best of a few, as the machine may be building something else
        for n in 0..20 {
            if n >= 3 && best < 0.3 {
                break;
            }
            let start = Instant::now();
            let options = SurfaceOptions::default();
            let parts = place.parts();
            let floor = Surface::new(&floors, &place, &options).make(&surfaces_core::Parts { floors: parts.floors, ..Default::default() });
            let wall = Surface::new(&walls, &place, &SurfaceOptions { over: true, lift: 0.012, ..options }).make(&surfaces_core::Parts { faces: parts.faces, ..Default::default() });
            best = best.min(start.elapsed().as_secs_f32());
            texels = floor.texels() + wall.texels();
        }
        println!("{name}: {} faces, {texels} texels in {:.0} ms", place.faces.len(), best * 1000.0);
        assert!(best < 0.3, "{name}: {best} s");
    }
}
