#[cfg(test)]
mod tests {
    use crate::checks::{cover, file, starter};
    use covers_core::{Cover, CoverOptions, CoverVertex, Form, Ground, STARTING_POINTS, Sprig, TILE};
    use placement_core::sample_space;

    #[test]
    fn any_square_metre_built_alone_is_the_same_as_in_the_field() {
        for (name, _) in STARTING_POINTS {
            let ground = Ground::new(sample_space("Hills").unwrap());
            let file = starter(name);
            let whole = Cover::new(&file, &ground, &CoverOptions::default());
            let tiles = whole.tiles();
            let field: Vec<Sprig> = tiles.iter().flat_map(|x| whole.grow(*x)).collect();
            let mut at = 0;
            for tile in tiles.iter().take(12) {
                let origin = whole.origin(*tile);
                let mut built = vec![];
                for z in 0..TILE {
                    for x in 0..TILE {
                        // a cover of its own, that has grown nothing else
                        let alone = if x + z == 0 { Cover::new(&file, &ground, &CoverOptions::default()) } else { whole.clone() };
                        let square = alone.square([tile[0] * TILE + x, tile[1] * TILE + z]);
                        assert_eq!(square, field[at..at + square.len()], "{name}");
                        at += square.len();
                        built.push(alone.mesh(&square, origin, 3));
                    }
                }
                // and so are its corners, to the last bit
                let bits = |x: &CoverVertex| -> Vec<u32> {
                    x.position
                        .iter()
                        .chain(&x.normal)
                        .chain(&x.uv)
                        .chain(&[x.up, x.lean, x.flutter, x.phase, x.inner, x.layer as f32])
                        .chain(&x.root)
                        .map(|x| x.to_bits())
                        .collect()
                };
                let mut corners: Vec<Vec<u32>> = whole.tile(*tile, 3).vertices.iter().map(bits).collect();
                let mut own: Vec<Vec<u32>> = built
                    .iter()
                    .flat_map(|x| x.vertices.iter().map(bits))
                    .collect();
                corners.sort();
                own.sort();
                assert!(corners == own, "{name}");
            }
        }
    }

    #[test]
    fn ground_without_an_end_grows_the_same_as_a_piece_of_it() {
        let file = starter("Meadow");
        let options = CoverOptions::default();
        let (endless, patch) = (Cover::new(&file, &Ground::endless(), &options), Cover::new(&file, &Ground::patch(40.0, 40.0), &options));
        assert_eq!(endless.square([3, -7]), patch.square([3, -7]));
        // far out, and as thick there as here
        let far = endless.square([400_000, -250_000]).len() as f32;
        let near = (0..50)
            .map(|i| endless.square([i, 9]).len() as f32)
            .sum::<f32>()
            / 50.0;
        assert!(far > near * 0.5 && far < near * 2.0, "{far} {near}");
        assert_eq!((endless.bounds(), endless.count(), endless.tiles().len()), (None, None, 0));
        assert!(!endless.in_reach([0.0, 1.7, 0.0]).is_empty());
    }

    #[test]
    fn no_seam_shows_where_two_tiles_meet() {
        let ground = Ground::patch(64.0, 64.0);
        for name in ["Meadow", "Lawn", "Clover"] {
            let grown = Cover::new(&starter(name), &ground, &CoverOptions::default());
            // everything rooted within a strip 0.25 m wide, by how far it is from the nearest line between tiles
            let mut strips = [[0.0f64; 6]; 8];
            for tile in grown.tiles() {
                for sprig in grown.grow(tile) {
                    let [x, _, z] = sprig.root.place;
                    if x.abs() > 28.0 || z.abs() > 28.0 || sprig.layer != 0 {
                        continue;
                    }
                    let from = (x / 4.0 - (x / 4.0).round()).abs() * 4.0;
                    let strip = &mut strips[((from / 0.25) as usize).min(7)];
                    let (size, bend) = match sprig.form {
                        Form::Strand { height, bend, .. } => (height, bend),
                        other => (other.size(), 0.0),
                    };
                    for (i, x) in [1.0, size, bend, sprig.root.ahead[0], sprig.root.ahead[2], sprig.hue as f32]
                        .into_iter()
                        .enumerate()
                    {
                        strip[i] += x as f64;
                    }
                }
            }
            let mean = |i: usize| strips.iter().map(|x| x[i] / x[0]).sum::<f64>() / 8.0;
            let count = strips.iter().map(|x| x[0]).sum::<f64>() / 8.0;
            // the strips at the lines are no different from those furthest from them
            for strip in &strips {
                assert!((strip[0] / count - 1.0).abs() < 0.04, "{name}: {} of {count}", strip[0]);
                for (i, close) in [(1, 0.05 * mean(1)), (2, 0.03), (3, 0.08), (4, 0.08), (5, 1.2)] {
                    let own = strip[i] / strip[0];
                    assert!((own - mean(i)).abs() < close, "{name} {i}: {own} and {}", mean(i));
                }
            }
        }
    }

    #[test]
    fn neighbours_agree() {
        let grown = cover(
            "fields: { tall: { size: 5, from: 0.2 }, lean: { size: 5, turn: 60, heading: 30 }, hue: { size: 5 } }
layers: [{ id: a, element: strand, density: 60, height: { value: 1, vary: 0, by: tall }, bend: { value: 0.5, by: lean }, colour_by: hue, colours: [['000000', '000000'], ['ffffff', 'ffffff']] }]",
            &Ground::endless(),
        );
        let all: Vec<Sprig> = (0..8).flat_map(|i| grown.square([i, 0])).collect();
        let mut pairs = 0;
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let near = (0..3)
                    .map(|k| (a.root.place[k] - b.root.place[k]).powi(2))
                    .sum::<f32>()
                    .sqrt();
                if near < 0.1 {
                    pairs += 1;
                    assert!((a.form.size() - b.form.size()).abs() < 0.12, "{a:?} {b:?}");
                    assert!(a.hue.abs_diff(b.hue) <= 4, "{} {}", a.hue, b.hue);
                    // within a little of the same way
                    assert!(
                        (0..3)
                            .map(|k| a.root.ahead[k] * b.root.ahead[k])
                            .sum::<f32>()
                            > 0.55
                    );
                }
            }
        }
        assert!(pairs > 100, "{pairs}");
        let sizes: Vec<f32> = all.iter().map(|x| x.form.size()).collect();
        let span = sizes.iter().copied().fold(0.0, f32::max) - sizes.iter().copied().fold(9.0, f32::min);
        assert!(span > 0.3, "it is not the same everywhere either: {span}");
    }

    #[test]
    fn what_it_says_is_there_is_what_is_grown() {
        for name in ["Meadow", "Moss", "Leaf litter", "Fur"] {
            let grown = Cover::new(&starter(name), &Ground::patch(40.0, 40.0), &CoverOptions::default());
            let (mut said, mut there) = (vec![[0.0f32; 2]; 3], vec![[0.0f32; 2]; 3]);
            for sx in -6..6 {
                for sz in -6..6 {
                    for i in 0..64 {
                        let at = grown.at(sx as f32 + ((i % 8) as f32 + 0.5) / 8.0, sz as f32 + ((i / 8) as f32 + 0.5) / 8.0);
                        for x in &at.layers {
                            let n = starter(name)
                                .layers
                                .iter()
                                .position(|l| l.id == x.id)
                                .unwrap();
                            said[n][0] += x.density / 64.0;
                            said[n][1] += x.density * x.size / 64.0;
                        }
                    }
                    for sprig in grown.square([sx, sz]) {
                        there[sprig.layer as usize][0] += 1.0;
                        there[sprig.layer as usize][1] += sprig.form.size();
                    }
                }
            }
            for (said, there) in said.iter().zip(&there).filter(|x| x.1[0] > 200.0) {
                assert!((said[0] / there[0] - 1.0).abs() < 0.08, "{name}: said {} and {} grew", said[0], there[0]);
                assert!((said[1] / said[0] / (there[1] / there[0]) - 1.0).abs() < 0.05, "{name}: said {} m and {} m grew", said[1] / said[0], there[1] / there[0]);
            }
            let count = grown.count().unwrap() as f32;
            let real = grown
                .tiles()
                .iter()
                .map(|x| grown.grow(*x).len())
                .sum::<usize>() as f32;
            assert!((count / real - 1.0).abs() < 0.03, "{name}: {count} and {real}");
        }
    }

    #[test]
    fn at_names_what_is_there() {
        let mut space = placement_core::Space::new(20, 20, 1.0);
        space.tag_where("left", |x| x[0] < 10.0);
        let grown = cover(
            "maps: [{ id: side, type: tag, values: { left: 1 } }]
layers: [{ id: low, element: chip, density: 90, needs: { side: [0, 0.4] } }, { id: high, element: strand, density: 200, height: 1.2, needs: { side: [0.6, 1] } }]",
            &Ground::new(space),
        );
        let (left, right) = (grown.at(5.0, 10.0), grown.at(15.0, 10.0));
        assert_eq!((left.kind.as_deref(), right.kind.as_deref()), (Some("high"), Some("low")));
        assert!(left.height > 1.0 && right.height < 0.05 && left.thick > 0.9);
        assert_eq!(grown.at(-5.0, 0.0), Default::default());
    }

    #[test]
    fn changing_one_layer_or_the_density_moves_nothing_that_stays() {
        let text = "layers: [{ id: a, element: strand, density: 50 }, { id: b, element: chip, density: 40 }]";
        let places = |text: &str, layer: u16| -> Vec<[u32; 3]> {
            cover(text, &Ground::endless())
                .square([2, 5])
                .iter()
                .filter(|x| x.layer == layer)
                .map(|x| x.root.place.map(f32::to_bits))
                .collect()
        };
        let before = places(text, 0);
        assert_eq!(before.len(), 50);
        assert_eq!(before, places(&text.replace("density: 40", "density: 90, size: 1"), 0));
        let more = places(&text.replace("density: 50", "density: 80"), 0);
        assert!(more.len() == 80 && before.iter().all(|x| more.contains(x)));
        assert_ne!(before, places(&text.replace("density: 50", "density: 50, reseed: 2"), 0));
        assert_ne!(places(text, 1), places(&text.replace("id: b", "id: c"), 1));
    }

    #[test]
    fn clumps_and_gaps_gather_it_without_changing_how_much_there_is() {
        let of = |more: &str| {
            let grown = cover(&format!("layers: [{{ id: a, element: strand, density: 60{more} }}]"), &Ground::endless());
            let all: Vec<Sprig> = (0..144)
                .flat_map(|i| grown.square([i % 12, i / 12]))
                .collect();
            // how unevenly squares of 20 cm are filled
            let mut counts = std::collections::HashMap::<[i32; 2], f32>::new();
            for x in &all {
                *counts
                    .entry([x.root.place[0], x.root.place[2]].map(|x| (x * 5.0).floor() as i32))
                    .or_default() += 1.0;
            }
            let mean = all.len() as f32 / 3600.0;
            (all.len(), counts.values().map(|x| (x - mean).powi(2)).sum::<f32>() / 3600.0)
        };
        let (even, clumped, gappy) = (of(""), of(", clump: 0.8"), of(", gaps: 0.4"));
        assert_eq!(even.0, clumped.0);
        assert!(clumped.1 > even.1 * 3.0, "{even:?} {clumped:?}");
        assert!((0.3..0.75).contains(&(gappy.0 as f32 / even.0 as f32)), "{gappy:?}");
        // spread more evenly than by chance alone, where it would be as large as the mean
        assert!(even.1 < 60.0 / 25.0 * 0.6, "{even:?}");
    }

    #[test]
    fn what_later_systems_read_is_in_the_format_and_does_nothing_yet() {
        let text = |more: &str| format!("layers: [{{ id: a, element: strand, density: 30{more} }}, {{ id: b, element: chip, density: 30{more} }}]");
        let (plain, set) = (text(""), text(", presses: 0.2, rises: 60, cuts: false, burns: 1, regrows: 3, burnt_colours: ['000000', '111111'], frozen_colours: ['ffffff', 'eeeeee']"));
        let [a, b] = [plain, set].map(|x| cover(&x, &Ground::endless()));
        for step in 0..a.near_far.steps.len() {
            assert_eq!(a.tile([0, 0], step), b.tile([0, 0], step));
        }
        assert_eq!((a.picture(), a.at(1.0, 1.0)), (b.picture(), b.at(1.0, 1.0)));
        assert_eq!(file(&text(", burns: 1")).layers[0].number("burns"), 1.0);
        // every corner says where its element is rooted, how far along it it is and what its phase is
        let stiff = cover(&text(", stiffness: 0.7"), &Ground::endless());
        assert_eq!(stiff.foliage[0].stiffness, 0.7);
        let mesh = stiff.tile([0, 0], 0);
        assert!(mesh.vertices.iter().all(|v| (0.0..=1.0).contains(&v.phase)));
        assert!(mesh.vertices.iter().any(|v| v.up == 0.0) && mesh.vertices.iter().any(|v| v.up == 1.0));
    }
}
