#[cfg(test)]
mod tests {
    use crate::checks::pile;
    use piles_core::{PileGroup, PileOptions, STARTING_POINTS, build};

    #[test]
    fn many_piles_share_one_picture_and_one_mesh() {
        let mut group = PileGroup::default();
        let mut triangles = [0; 3];
        let mut looks = vec![];
        let mut pieces = 0;
        for n in 0..24u64 {
            let (_, text) = STARTING_POINTS[n as usize % STARTING_POINTS.len()];
            let options = PileOptions::seed(n);
            let built = group.add(&pile(text), &options, [n as f32 * 5.0, 1.0, 0.0], n as f32 * 30.0);
            for (sum, level) in triangles.iter_mut().zip(&built.levels) {
                *sum += level.mesh.triangles();
            }
            pieces += built.placed.len() as u32;
            // what it looks like by itself
            let alone = build(&pile(text), &options);
            looks.extend(
                alone.levels[0]
                    .mesh
                    .vertices
                    .iter()
                    .map(|v| alone.picture.sample(v.uv)),
            );
        }
        assert!(!group.palette.full);
        let all = group.finish();
        assert_eq!(
            all.levels
                .iter()
                .map(|x| x.mesh.triangles())
                .collect::<Vec<_>>(),
            triangles
        );
        assert!(all.width() > 110.0);
        let mesh = &all.levels[0].mesh;
        assert_eq!(mesh.vertices.len(), looks.len());
        for (v, alone) in mesh.vertices.iter().zip(&looks) {
            let shared = all.picture.sample(v.uv);
            assert!((0..3).all(|i| shared[i].abs_diff(alone[i]) <= 12), "{shared:?} {alone:?}");
        }
        assert_eq!(
            mesh.vertices
                .iter()
                .filter(|v| v.piece != piles_core::NOT_A_PIECE)
                .map(|v| v.piece)
                .max(),
            Some(pieces - 1)
        );
    }
}
