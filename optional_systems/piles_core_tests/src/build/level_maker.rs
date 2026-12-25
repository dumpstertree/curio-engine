#[cfg(test)]
mod tests {
    use crate::checks::pile;
    use piles_core::{Built, Colour, PileOptions, STARTING_POINTS, build};

    fn colours(built: &Built) -> Vec<([f32; 3], [f32; 3])> {
        let mesh = &built.levels[0].mesh;
        mesh.vertices
            .iter()
            .map(|v| {
                let [r, g, b, _] = built.picture.sample(v.uv);
                (v.position, [r, g, b].map(|x| x as f32 / 255.0))
            })
            .collect()
    }

    fn mean(list: impl Iterator<Item = [f32; 3]>) -> [f32; 3] {
        let (sum, n) = list.fold(([0.0; 3], 0.0), |(s, n), x| ([s[0] + x[0], s[1] + x[1], s[2] + x[2]], n + 1.0f32));
        sum.map(|x| x / n.max(1.0))
    }

    #[test]
    fn each_level_is_cheaper_and_keeps_the_outline() {
        for (name, text) in STARTING_POINTS {
            for seed in 0..10 {
                let built = build(&pile(text), &PileOptions::seed(seed));
                assert_eq!(built.levels.len(), 3);
                let size = |i: usize| {
                    [0, 1, 2].map(|k| {
                        let (lo, hi) = built.levels[i]
                            .mesh
                            .vertices
                            .iter()
                            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v.position[k].max(if k == 1 { 0.0 } else { f32::MIN })), hi.max(v.position[k])));
                        hi - lo
                    })
                };
                for i in 1..3 {
                    assert!(built.levels[i].mesh.triangles() < built.levels[i - 1].mesh.triangles(), "{name} seed {seed} level {i}");
                    for k in 0..3 {
                        let share = size(i)[k] / size(0)[k];
                        assert!((0.75..1.2).contains(&share), "{name} seed {seed} level {i}: {share} of its size along {k}");
                    }
                }
            }
        }
    }

    #[test]
    fn it_is_darker_between_pieces_and_paler_at_edges() {
        let look = |fields: &str| {
            let text = format!("scale: 1\nheap: {{ width: 1.5 }}\ncolours: [[\"808080\", \"808080\"]]\nvary: 0\n{fields}\npieces: [{{ id: a, shape: block, count: 25, size: 0.4 }}]\n");
            mean(
                colours(&build(&pile(&text), &PileOptions::seed(1)))
                    .into_iter()
                    .map(|x| x.1),
            )[0]
        };
        let plain = look("edges: 0\nunder_dark: 0");
        assert!((plain - 0.5).abs() < 0.03, "{plain}");
        assert!(look("edges: 0\nunder_dark: 0.8") < plain - 0.05);
        assert!(look("edges: 0.8\nunder_dark: 0") > plain + 0.05);
    }

    #[test]
    fn a_coating_the_ground_and_a_tint_colour_it() {
        let text = |fields: &str| format!("scale: 1\nheap: {{ height: 0 }}\ncolours: [[\"808080\", \"808080\"]]\nvary: 0\nedges: 0\nunder_dark: 0\n{fields}\npieces: [{{ id: a, shape: stone, count: 1, to: 0, size: 1, sink: 0 }}]\n");
        let seen = |fields: &str| colours(&build(&pile(&text(fields)), &PileOptions::seed(1)));
        let moss = seen("cover: 0.5\ncover_colours: [\"00ff00\", \"00ff00\"]");
        let top = mean(moss.iter().filter(|x| x.0[1] > 0.5).map(|x| x.1));
        let foot = mean(moss.iter().filter(|x| x.0[1] < 0.2).map(|x| x.1));
        assert!(top[1] > top[0] + 0.2 && foot[1] < foot[0] + 0.12, "{top:?} {foot:?}");
        let ground = seen("ground_colour: \"ff0000\"\nground_blend: 0.3");
        let top = mean(ground.iter().filter(|x| x.0[1] > 0.5).map(|x| x.1));
        let foot = mean(ground.iter().filter(|x| x.0[1] < 0.1).map(|x| x.1));
        assert!(foot[0] > foot[1] + 0.3 && top[0] < top[1] + 0.05, "{top:?} {foot:?}");
        let options = PileOptions {
            seed: 1,
            tint: Some((Colour::new(0.0, 0.0, 1.0), 0.5)),
            ..Default::default()
        };
        let blue = mean(
            colours(&build(&pile(&text("")), &options))
                .into_iter()
                .map(|x| x.1),
        );
        assert!(blue[2] > blue[0] + 0.3, "{blue:?}");
    }
}
