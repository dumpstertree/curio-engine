#[cfg(test)]
mod tests {
    use surfaces_core::{FIELDS, FOLLOWS, FieldKind, LayerType, OWN_MAPS, Owner, PATTERNS, STARTING_POINTS, field, fields_of};

    #[test]
    fn every_layer_has_an_amount_a_size_a_seed_and_a_place() {
        for kind in LayerType::ALL {
            for name in ["amount", "size", "with_age", "reseed", "needs", "likes", "clear", "leaves"] {
                assert!(field(name, Owner::Layer(kind)).is_some(), "{name} on {kind:?}");
            }
            // what is missing shows the base's colours, and a mark is its picture's
            assert_eq!(field("colours", Owner::Layer(kind)).is_some(), !matches!(kind, LayerType::Missing | LayerType::Mark), "{kind:?}");
        }
        for name in ["kind", "size", "gap", "turn", "colours", "uneven", "edge", "veins", "grain", "border"] {
            assert!(field(name, Owner::Pattern).is_some(), "{name}");
        }
    }

    #[test]
    fn every_field_says_what_it_does_and_has_a_sane_range() {
        for f in FIELDS {
            assert!(!f.help.is_empty(), "{}", f.name);
            if matches!(f.kind, FieldKind::Number | FieldKind::Whole) {
                let default = f.default.setting().number();
                assert!(f.min <= f.max && default >= f.min && default <= f.max, "{} default {default}", f.name);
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
    fn no_material_or_place_is_built_in() {
        let mut subjects: Vec<String> = ["moss", "stone", "wood", "metal", "rust", "blood", "crypt", "deck", "road", "earth", "damp", "soot", "lamp", "water", "dungeon"]
            .map(str::to_string)
            .to_vec();
        // but for the patterns, which have the names of what they are like
        subjects.extend(
            STARTING_POINTS
                .iter()
                .map(|x| x.0.to_lowercase())
                .filter(|x| !PATTERNS.contains(&x.as_str())),
        );
        let words = FIELDS
            .iter()
            .flat_map(|f| [f.name, f.group])
            .chain(LayerType::ALL.map(|x| x.name()))
            .chain(PATTERNS.iter().chain(FOLLOWS).chain(OWN_MAPS).copied());
        for word in words {
            assert!(!subjects.iter().any(|x| word.contains(x.as_str())), "{word}");
        }
    }
}
