#[cfg(test)]
mod tests {
    use curio_core::{Color, EditableField, FieldState, Quaternion, Vector3};

    /// Takes edits for some of its fields only, as most real types do.
    #[derive(Clone)]
    struct Probe {
        speed: f32,
        // never above 1
        share: f32,
        count: u32,
        color: Color,
        place: Vector3,
        turn: Quaternion,
        label: String,
        mode: String,
        derived: usize,
    }

    impl Probe {
        fn new() -> Probe {
            Probe {
                speed: 2.0,
                share: 1.0,
                count: 0,
                color: Color::white(),
                place: Vector3::zero(),
                turn: Quaternion::identity(),
                label: "hello".to_string(),
                mode: "slow".to_string(),
                derived: 3,
            }
        }
        fn set(&mut self, field: &str, value: &str) {
            match field {
                "speed" => self.speed = value.parse().unwrap_or(self.speed),
                "share" => {
                    self.share = value
                        .parse::<f32>()
                        .map(|x| x.clamp(0.0, 1.0))
                        .unwrap_or(self.share)
                }
                "count" => self.count = value.parse().unwrap_or(self.count),
                "color" => self.color = value.parse().unwrap_or(self.color),
                "place" => self.place = value.parse().unwrap_or(self.place),
                "turn" => {
                    self.turn = value
                        .parse()
                        .map(Quaternion::from_euler)
                        .unwrap_or(self.turn)
                }
                "label" => self.label = value.to_string(),
                "mode" if ["slow", "fast"].contains(&value) => self.mode = value.to_string(),
                _ => {}
            }
        }
        fn fields(&self) -> Vec<FieldState> {
            vec![
                FieldState::new("speed", self.speed),
                FieldState::new("share", self.share),
                FieldState::new("count", self.count),
                FieldState::new("color", self.color),
                FieldState::new("place", self.place),
                FieldState::new("turn", self.turn),
                FieldState::new("label", &self.label),
                FieldState::new("mode", &self.mode),
                FieldState::new("derived", self.derived),
                FieldState::new("list", vec![1, 2]),
            ]
        }
    }

    fn find(probe: &Probe, options: fn(&str) -> &'static [&'static str]) -> Vec<EditableField> {
        EditableField::find("probe", &probe.fields(), options, |field, value| {
            let mut copy = probe.clone();
            copy.set(field, value);
            copy.fields()
        })
    }

    #[test]
    fn only_fields_that_take_a_value_are_found() {
        let probe = Probe::new();
        let found: Vec<String> = find(&probe, |_| &[]).into_iter().map(|x| x.field).collect();
        assert_eq!(found, ["speed", "share", "count", "color", "place", "turn", "label"], "a clamped number still counts; a choice nobody listed and a derived number do not");
        assert_eq!(probe.speed, 2.0, "trying does not touch the original");
    }

    #[test]
    fn a_field_with_options_is_found_by_them() {
        let options: fn(&str) -> &'static [&'static str] = |field| if field == "mode" { &["slow", "fast"] } else { &[] };
        let mode = find(&Probe::new(), options)
            .into_iter()
            .find(|x| x.field == "mode")
            .unwrap();
        assert_eq!((mode.component.as_str(), mode.options), ("probe", vec!["slow".to_string(), "fast".to_string()]));
    }
}
