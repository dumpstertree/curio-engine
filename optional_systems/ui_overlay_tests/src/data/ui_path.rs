#[cfg(test)]
mod tests {
    use curio_core::Vector2;
    use ui_overlay::{UiPath, UiPathCommand};

    fn near(a: Vector2, b: Vector2) -> bool {
        (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01
    }

    fn end_point(command: &UiPathCommand) -> Option<Vector2> {
        match *command {
            UiPathCommand::MoveTo(p) | UiPathCommand::LineTo(p) | UiPathCommand::CubicTo(_, _, p) => Some(p),
            UiPathCommand::Close => None,
        }
    }

    #[test]
    fn relative_and_absolute_lines_resolve_to_absolute_points() {
        let path = UiPath::parse("M10 10 h5 v5 H0 V0 l2,3 L1 1z");
        let ends: Vec<Vector2> = path.commands.iter().filter_map(end_point).collect();
        let want = [(10.0, 10.0), (15.0, 10.0), (15.0, 15.0), (0.0, 15.0), (0.0, 0.0), (2.0, 3.0), (1.0, 1.0)];
        assert_eq!(ends.len(), want.len(), "{:?}", path);
        for (got, (x, y)) in ends.iter().zip(want) {
            assert!(near(*got, Vector2::new(x, y)), "{:?} vs ({x}, {y})", got);
        }
        assert_eq!(path.commands.last(), Some(&UiPathCommand::Close));
    }

    #[test]
    fn compact_numbers_and_implicit_lines_after_a_move_parse() {
        // "-5.5.5" is -5.5 then .5; extra pairs after M are lines
        let path = UiPath::parse("M0,0 10-5.5.5 1e1 2 3");
        let ends: Vec<Vector2> = path.commands.iter().filter_map(end_point).collect();
        assert_eq!(ends.len(), 4, "{:?}", path);
        assert!(near(ends[1], Vector2::new(10.0, -5.5)));
        assert!(near(ends[2], Vector2::new(0.5, 1.0e1)));
        assert!(near(ends[3], Vector2::new(2.0, 3.0)));
        assert!(matches!(path.commands[3], UiPathCommand::LineTo(_)));
    }

    #[test]
    fn curves_and_arcs_end_where_the_data_says() {
        let path = UiPath::parse("M0 0 C10 0 10 10 0 10 s-10 10 0 20 Q5 25 10 20 t10 0 A5 5 0 0 1 30 20 a5 5 0 1 0 10 0");
        let ends: Vec<Vector2> = path.commands.iter().filter_map(end_point).collect();
        assert!(near(ends[1], Vector2::new(0.0, 10.0)));
        assert!(near(ends[2], Vector2::new(0.0, 30.0)));
        assert!(near(ends[3], Vector2::new(10.0, 20.0)));
        assert!(near(ends[4], Vector2::new(20.0, 20.0)));
        assert!(near(*ends.last().unwrap(), Vector2::new(40.0, 20.0)), "{:?}", ends);
        assert!(
            path.commands
                .iter()
                .all(|c| !matches!(c, UiPathCommand::LineTo(_)))
        );
    }

    #[test]
    fn arc_flags_may_run_together() {
        let spaced = UiPath::parse("M0 0 A5 5 0 0 1 10 0");
        let packed = UiPath::parse("M0 0A5 5 0 0110 0");
        assert_eq!(spaced, packed);
    }

    #[test]
    fn malformed_data_keeps_the_commands_before_it() {
        let path = UiPath::parse("M0 0 L10 0 L10 ? L0 10");
        assert_eq!(path.commands.len(), 2, "{:?}", path);
    }

    #[test]
    fn svg_output_parses_back_to_the_same_path() {
        // written to 3 decimals, so the quadratic's thirds come back rounded
        let path = UiPath::parse("m1 2 l3 4 c1 1 2 2 3 3 q1 0 2 1 z");
        let back = UiPath::parse(&path.to_svg());
        assert_eq!(back.commands.len(), path.commands.len());
        for (a, b) in back.commands.iter().zip(&path.commands) {
            match (a, b) {
                (UiPathCommand::CubicTo(a1, a2, a3), UiPathCommand::CubicTo(b1, b2, b3)) => assert!(near(*a1, *b1) && near(*a2, *b2) && near(*a3, *b3)),
                _ => assert_eq!(a, b),
            }
        }
    }

    #[test]
    fn map_moves_control_points_too() {
        let path = UiPath::parse("M0 0 C1 0 2 1 2 2").map(|p| Vector2::new(p.x + 10.0, p.y * 2.0));
        assert_eq!(path.commands[1], UiPathCommand::CubicTo(Vector2::new(11.0, 0.0), Vector2::new(12.0, 2.0), Vector2::new(12.0, 4.0)));
    }

    #[test]
    fn flatten_splits_subpaths_and_hugs_curves() {
        let polygons = UiPath::parse("M0 0 H10 V10 Z M20 0 H30 V10 H20").flatten(0.1);
        assert_eq!(polygons.len(), 2);
        assert_eq!(polygons[0].len(), 3);
        assert_eq!(polygons[1].len(), 4);
        let circle = UiPath::ellipse(0.0, 0.0, 100.0, 100.0).flatten(0.1);
        assert_eq!(circle.len(), 1);
        assert!(circle[0].len() > 16);
        for p in &circle[0] {
            let r = ((p.x - 50.0).powi(2) + (p.y - 50.0).powi(2)).sqrt();
            assert!((r - 50.0).abs() < 0.2, "{r}");
        }
    }
}
