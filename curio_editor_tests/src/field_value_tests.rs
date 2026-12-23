#[cfg(test)]
mod tests {
    use crate::field_value::FieldValue;
    use curio_core::{Color, FieldState, Quaternion, Vector2, Vector3};
    use serde::Serialize;

    fn value<T: Serialize>(of: T) -> FieldValue {
        FieldValue::from_json(&FieldState::new("field", of).data)
    }

    #[test]
    fn values_are_written_as_the_engine_reads_them() {
        assert_eq!(value(true).to_text().unwrap(), "true");
        assert_eq!(value(3u32).to_text().unwrap(), "3", "a whole number stays one, or an integer field would refuse it");
        assert_eq!(value(0.1f32).to_text().unwrap(), "0.1");
        assert_eq!(value("a: b").to_text().unwrap(), "a: b");
        let place = Vector3::new(1.0, -2.5, 0.1);
        assert_eq!(value(place).to_text().unwrap().parse::<Vector3>().unwrap(), place);
        let size = Vector2::new(3.0, 4.0);
        assert_eq!(value(size).to_text().unwrap().parse::<Vector2>().unwrap(), size);
    }

    #[test]
    fn colours_keep_their_channels_in_both_forms() {
        let color = Color::new_hex("#ff8040");
        for written in [value(color), value(color.as_hex())] {
            let FieldValue::Color { rgba, .. } = &written else { panic!("{written:?}") };
            assert!(rgba[0] > 0.99 && rgba[2] < 0.26 && rgba[3] == 1.0, "{rgba:?}");
            let back = written.to_text().unwrap().parse::<Color>().ok().unwrap();
            assert_eq!(back.as_hex(), color.as_hex());
        }
        assert_eq!(value("#1 pilot"), FieldValue::Text("#1 pilot".to_string()));
    }

    #[test]
    fn a_rotation_is_shown_and_written_in_degrees() {
        let turn = Quaternion::from_euler(Vector3::new(10.0, 35.0, -20.0));
        let FieldValue::Rotation(degrees) = value(turn) else { panic!("not a rotation") };
        for (shown, set) in degrees.iter().zip([10.0, 35.0, -20.0]) {
            assert!((shown - set).abs() < 0.01, "{degrees:?}");
        }
        let back = Quaternion::from_euler(value(turn).to_text().unwrap().parse().unwrap());
        assert!((back.w - turn.w).abs() < 1e-4 && (back.y - turn.y).abs() < 1e-4);
    }

    #[test]
    fn values_without_a_written_form_are_only_shown() {
        assert_eq!(value(Option::<i32>::None).to_text(), None);
        assert_eq!(value(vec![1, 2]).to_text(), None);
        let shape = value(r#"{"radius":2.0}"#);
        assert!(shape.to_text().is_some(), "text stays text until it is only to be read");
        assert_eq!(shape.unpacked(), FieldValue::Map(vec![("radius".to_string(), FieldValue::Float(2.0))]));
    }

    #[test]
    fn angles_that_turn_the_same_way_are_the_same_rotation() {
        let rotation = |x: f64, y: f64, z: f64| FieldValue::Rotation(vec![x, y, z]);
        assert!(rotation(0.0, 100.0, 0.0).is_same_rotation(&rotation(180.0, 80.0, 180.0)));
        assert!(rotation(0.0, 370.0, 0.0).is_same_rotation(&rotation(0.0, 10.0, 0.0)));
        assert!(!rotation(0.0, 100.0, 0.0).is_same_rotation(&rotation(0.0, 80.0, 0.0)));
        assert!(!rotation(0.0, 0.0, 0.0).is_same_rotation(&FieldValue::Vector(vec![0.0, 0.0, 0.0])));
    }
}
