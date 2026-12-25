#[cfg(test)]
mod tests {
    use crate::checks::{cover, seen, starter, to_linear};
    use covers_core::{Colour, Cover, CoverOptions, Ground, STARTING_POINTS};

    #[test]
    fn the_ground_takes_the_colour_of_the_cover_that_stood_on_it() {
        for (name, _) in STARTING_POINTS {
            let grown = Cover::new(&starter(name), &Ground::endless(), &CoverOptions::default());
            for tile in [[0, 0], [5, -3], [-9, 4]] {
                let origin = grown.origin(tile);
                let all = seen(&grown, &grown.tile(tile, 0), origin);
                let area: f32 = all.iter().map(|x| x.area).sum();
                if area < 1.0 {
                    continue;
                }
                let own = [0, 1, 2].map(|k| all.iter().map(|x| x.colour[k] * x.area).sum::<f32>() / area);
                let stain = grown.stain([origin[0], origin[2]], [origin[0] + 4.0, origin[2] + 4.0], 4.0);
                let (mut sum, mut weight) = ([0.0; 3], 0.0);
                for p in stain.picture.rgba.chunks(4) {
                    (0..3).for_each(|k| sum[k] += to_linear(p[k] as f32 / 255.0) * p[3] as f32);
                    weight += p[3] as f32;
                }
                for k in 0..3 {
                    let took = sum[k] / weight;
                    assert!((took - own[k]).abs() < 0.03 + own[k] * 0.12, "{name} {k}: the ground is {took} and the cover {}", own[k]);
                }
            }
        }
    }

    #[test]
    fn bare_ground_is_not_stained_and_thick_cover_hides_it() {
        let grown = cover("layers: [{ id: a, element: strand, density: 300, height: 0.5, width: 0.03, gaps: 0.4, gap_size: 3, stain: 1 }]", &Ground::endless());
        let stain = grown.stain([0.0; 2], [20.0; 2], 2.0);
        let (mut bare, mut thick) = (0, 0);
        for y in 0..stain.picture.height {
            for x in 0..stain.picture.width {
                let at = grown.at((x as f32 + 0.5) / 2.0, (y as f32 + 0.5) / 2.0);
                let alpha = stain.picture.get(x, y)[3];
                if at.density == 0.0 {
                    bare += 1;
                    assert_eq!(alpha, 0);
                } else if at.thick > 0.98 {
                    thick += 1;
                    assert!(alpha > 245);
                }
            }
        }
        assert!(bare > 100 && thick > 100, "{bare} {thick}");
        // over ground of a colour it is solid, and bare ground keeps that colour
        let ground = Colour::parse("804020").unwrap();
        let solid = stain.over(ground);
        for (own, p) in stain.picture.rgba.chunks(4).zip(solid.rgba.chunks(4)) {
            assert_eq!(p[3], 255);
            assert!(own[3] != 0 || p[..3] == [0x80, 0x40, 0x20]);
        }
        let cut = stain.cut_out();
        assert!(
            cut.rgba
                .chunks(4)
                .zip(stain.picture.rgba.chunks(4))
                .all(|(a, b)| (b[3] > 0 || a[3] == 0) && (b[3] < 255 || a[3] == 255))
        );
        assert_eq!(grown.stain([0.0; 2], [-1.0; 2], 2.0).picture.rgba.len(), 0);
    }
}
