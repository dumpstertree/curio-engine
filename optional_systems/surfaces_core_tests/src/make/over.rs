#[cfg(test)]
mod tests {
    use crate::checks::{apart, room, starter, triangles};
    use surfaces_core::{Colour, Surface, SurfaceOptions};

    #[test]
    fn what_fades_out_fades_into_the_wall_s_own_colour() {
        let own = Colour::parse("8787ae").unwrap();
        let mut file = starter("Ageing only");
        file.layers.retain(|x| x.id == "damp" || x.id == "rain");
        let s = Surface::new(&file, &room(12.0, 5.0), &SurfaceOptions { over: true, own: Some(own), ..Default::default() });
        let made = s.make_all();
        let picture = &made.sheets[0].picture;
        let (mut soft, mut all) = (0, 0);
        for y in 0..picture.height {
            for x in 1..picture.width {
                let (a, b) = (picture.get(x - 1, y), picture.get(x, y));
                if a[3] != b[3] && a.iter().chain(&b).all(|v| *v > 0 || a[3] != b[3]) && a[..3] != [0; 3] && b[..3] != [0; 3] {
                    all += 1;
                    let [r, g, z] = own.bytes();
                    soft += (apart(if a[3] > 0 { a } else { b }, [r, g, z, 0]) < 40) as i32;
                }
            }
        }
        assert!(all > 200 && soft * 100 > all * 95, "{soft} of {all}");
    }

    #[test]
    fn only_what_has_something_on_it_is_laid() {
        let mut file = starter("Ageing only");
        file.layers.retain(|x| x.id == "damp");
        let place = room(10.0, 6.0);
        let s = Surface::new(&file, &place, &SurfaceOptions { over: true, lift: 0.02, ..Default::default() });
        let made = s.make(&surfaces_core::Parts { faces: vec![0, 1, 2, 3], ..Default::default() });
        let laid = triangles(&made).len() / 2;
        assert!(laid > 10 && laid < 4 * 60 / 2, "{laid} of 240 squares");
        // the damp is at the foot, and stands just off the wall
        for (_, t) in triangles(&made) {
            let middle = [0, 1, 2].map(|k| (t[0].0[k] + t[1].0[k] + t[2].0[k]) / 3.0);
            assert!(middle[1] < 4.0);
            let off = middle[0]
                .min(middle[2])
                .min(10.0 - middle[0])
                .min(10.0 - middle[2]);
            assert!((off - 0.02).abs() < 1e-3, "{middle:?}");
        }
    }
}
