#[cfg(test)]
mod tests {
    use covers_core::{ElementType, FIELDS, FieldKind, MADE_PICTURES, Owner, STARTING_POINTS, field, fields_of};

    // every field the request names, by where it is set
    const LAYER: &[&str] = &["density", "gaps", "clump", "needs", "likes", "clear", "colours", "ground_blend", "tint", "under_dark", "lit_as_ground", "glow_through", "stain"];
    const OWN: &[(ElementType, &[&str])] = &[
        (ElementType::Strand, &["height", "width", "bend", "curl", "segments", "taper"]),
        (ElementType::Card, &["size", "picture", "upright"]),
        (ElementType::Chip, &["size", "thick", "flat", "tilt"]),
        (ElementType::Model, &["models"]),
    ];

    #[test]
    fn every_field_of_the_request_is_in_the_format() {
        for name in ["size", "from", "to", "turn"] {
            assert!(field(name, Owner::Pattern).is_some(), "{name}");
        }
        for (element, own) in OWN {
            for name in LAYER.iter().chain(*own) {
                assert!(field(name, Owner::Layer(*element)).is_some(), "{name} on {element:?}");
            }
        }
    }

    #[test]
    fn every_number_of_a_shape_can_vary_and_follow_a_field() {
        for name in ["height", "width", "bend", "curl"] {
            assert_eq!(field(name, Owner::Layer(ElementType::Strand)).unwrap().kind, FieldKind::Varying, "{name}");
        }
        assert!(
            field("density", Owner::Layer(ElementType::Card))
                .unwrap()
                .kind
                .follows()
        );
    }

    #[test]
    fn every_field_says_what_it_does_and_has_a_sane_range() {
        for f in FIELDS {
            assert!(!f.help.is_empty(), "{}", f.name);
            if matches!(f.kind, FieldKind::Number | FieldKind::Whole | FieldKind::Varying | FieldKind::Following) {
                assert!(f.min <= f.max, "{}", f.name);
                let default = f.default.setting().number();
                assert!(default >= f.min && default <= f.max, "{} default {default}", f.name);
            }
        }
    }

    #[test]
    fn nothing_has_one_field_twice() {
        for owner in Owner::all() {
            let names: Vec<&str> = fields_of(owner).map(|x| x.name).collect();
            for name in &names {
                assert_eq!(names.iter().filter(|x| *x == name).count(), 1, "{name} on {owner:?}");
            }
        }
    }

    #[test]
    fn no_kind_of_cover_is_built_in() {
        let mut subjects: Vec<String> = ["grass", "leaf", "leaves", "stone", "snow", "fur", "flower", "litter"]
            .map(str::to_string)
            .to_vec();
        subjects.extend(STARTING_POINTS.iter().map(|x| x.0.to_lowercase()));
        let words = FIELDS
            .iter()
            .filter(|f| f.name != "leaves")
            .flat_map(|f| [f.name, f.group])
            .chain(ElementType::ALL.map(|x| x.name()))
            .chain(MADE_PICTURES.iter().copied());
        for word in words {
            assert!(!subjects.iter().any(|x| word.contains(x.as_str())), "{word}");
        }
    }
}
