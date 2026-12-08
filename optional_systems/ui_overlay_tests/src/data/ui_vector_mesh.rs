#[cfg(test)]
mod tests {
    use curio_core::Vector2;
    use ui_overlay::{UiPath, UiVectorMesh};

    fn area(mesh: &UiVectorMesh) -> f32 {
        mesh.triangles
            .iter()
            .map(|[a, b, c]| {
                let (a, b, c) = (mesh.points[*a as usize], mesh.points[*b as usize], mesh.points[*c as usize]);
                ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs() * 0.5
            })
            .sum()
    }

    fn polygons(data: &str) -> Vec<Vec<Vector2>> {
        UiPath::parse(data).flatten(0.05)
    }

    // a 10x10 square with a 4x4 square inside, the inner one wound the same way or the other way
    const SAME_WAY: &str = "M0 0 H10 V10 H0 Z M3 3 H7 V7 H3 Z";
    const OTHER_WAY: &str = "M0 0 H10 V10 H0 Z M3 3 V7 H7 V3 Z";

    #[test]
    fn a_square_fills_its_area() {
        assert!((area(&UiVectorMesh::fill(&polygons("M0 0 H10 V10 H0 Z"), false)) - 100.0).abs() < 0.01);
    }

    #[test]
    fn fill_rules_decide_the_holes() {
        assert!((area(&UiVectorMesh::fill(&polygons(SAME_WAY), true)) - 84.0).abs() < 0.01);
        assert!((area(&UiVectorMesh::fill(&polygons(SAME_WAY), false)) - 100.0).abs() < 0.01);
        assert!((area(&UiVectorMesh::fill(&polygons(OTHER_WAY), false)) - 84.0).abs() < 0.01);
    }

    #[test]
    fn a_self_crossing_bow_tie_fills_both_lobes() {
        // the edges cross at (5, 5): two triangles of area 25 each
        let mesh = UiVectorMesh::fill(&polygons("M0 0 L10 10 L10 0 L0 10 Z"), false);
        assert!((area(&mesh) - 50.0).abs() < 0.01, "{}", area(&mesh));
    }

    #[test]
    fn an_ellipse_fills_close_to_pi_a_b() {
        let mesh = UiVectorMesh::fill(&UiPath::ellipse(0.0, 0.0, 40.0, 20.0).flatten(0.05), false);
        let want = std::f32::consts::PI * 20.0 * 10.0;
        assert!((area(&mesh) - want).abs() / want < 0.01, "{} vs {want}", area(&mesh));
    }

    #[test]
    fn boolean_combinations_follow_the_keep_rule() {
        let a = polygons("M0 0 H10 V10 H0 Z");
        let b = polygons("M5 0 H15 V10 H5 Z");
        let shapes = [(a.as_slice(), false), (b.as_slice(), false)];
        let union = UiVectorMesh::combine(&shapes, |inside| inside.iter().any(|i| *i));
        let intersection = UiVectorMesh::combine(&shapes, |inside| inside.iter().all(|i| *i));
        let difference = UiVectorMesh::combine(&shapes, |inside| inside[0] && !inside[1]);
        let exclude = UiVectorMesh::combine(&shapes, |inside| inside[0] != inside[1]);
        assert!((area(&union) - 150.0).abs() < 0.01);
        assert!((area(&intersection) - 50.0).abs() < 0.01);
        assert!((area(&difference) - 50.0).abs() < 0.01);
        assert!((area(&exclude) - 100.0).abs() < 0.01);
    }

    #[test]
    fn outline_edges_ring_the_filled_area_with_the_inside_marked() {
        let mesh = UiVectorMesh::fill(&polygons(OTHER_WAY), false);
        // 4 outer and 4 inner sides, each at least one edge
        let total: f32 = mesh
            .edges
            .iter()
            .map(|[a, b, _]| (mesh.points[*b as usize] - mesh.points[*a as usize]).magnitude())
            .sum();
        assert!((total - 56.0).abs() < 0.01, "{total}");
        for [a, b, inside] in &mesh.edges {
            let (a, b, c) = (mesh.points[*a as usize], mesh.points[*b as usize], mesh.points[*inside as usize]);
            let side = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            assert!(side.abs() > 0.0001);
        }
    }

    #[test]
    fn outlines_refilled_even_odd_cover_the_same_area() {
        let a = polygons("M0 0 H10 V10 H0 Z");
        let b = polygons("M3 3 H7 V7 H3 Z");
        let difference = UiVectorMesh::combine(&[(a.as_slice(), false), (b.as_slice(), false)], |inside| inside[0] && !inside[1]);
        let loops = difference.outlines();
        assert_eq!(loops.len(), 2, "{:?}", loops);
        assert!((area(&UiVectorMesh::fill(&loops, true)) - 84.0).abs() < 0.01);
    }

    #[test]
    fn nothing_to_fill_gives_no_triangles() {
        assert!(
            UiVectorMesh::fill(&polygons("M0 0 L10 10"), false)
                .triangles
                .is_empty()
        );
        assert!(UiVectorMesh::fill(&[], true).triangles.is_empty());
    }
}
