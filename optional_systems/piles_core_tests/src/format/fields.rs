#[cfg(test)]
mod tests {
    use piles_core::{FIELDS, FieldKind, Owner, ShapeType, field, fields_of};

    // every field the request names, by where it is set
    const PILE: &[&str] = &[
        "name",
        "note",
        "scale",
        "seeds",
        "heap.width",
        "heap.long",
        "heap.height",
        "heap.outline",
        "heap.profile",
        "heap.core",
        "max_triangles",
        "colours",
        "vary",
        "edges",
        "under_dark",
        "cover",
        "cover_colours",
        "cover_side",
        "ground_colour",
        "ground_blend",
        "tint",
        "tint_amount",
    ];
    const PIECE: &[&str] = &[
        "count",
        "from",
        "to",
        "bunch",
        "chance",
        "reseed",
        "rest",
        "tilt",
        "face",
        "sink",
        "overlap",
        "size",
        "tall",
        "wide",
        "flat_shaded",
        "colours",
        "vary",
        "edges",
        "cover",
        "cover_colours",
        "cover_side",
    ];

    #[test]
    fn every_field_of_the_request_is_in_the_format() {
        for name in PILE {
            assert!(field(name, Owner::Pile).is_some(), "{name}");
        }
        for shape in ShapeType::ALL {
            for name in PIECE {
                assert!(field(name, Owner::Piece(shape)).is_some(), "{name} on {shape:?}");
            }
        }
        let own = [
            (ShapeType::Stone, &["rough", "detail", "cuts"][..]),
            (ShapeType::Block, &["wear", "broken"]),
            (ShapeType::Rod, &["flat", "bend", "ends", "broken"]),
            (ShapeType::Disc, &["thick", "dish"]),
        ];
        for (shape, names) in own {
            for name in names
                .iter()
                .chain(&["at", "turn", "size", "mirror", "repeat"])
            {
                assert!(field(name, Owner::Part(shape)).is_some(), "{name} on a {shape:?} part");
            }
            for name in names {
                assert!(field(name, Owner::Piece(shape)).is_some(), "{name} on {shape:?}");
            }
        }
        assert!(field("models", Owner::Piece(ShapeType::Model)).is_some());
    }

    #[test]
    fn every_field_says_what_it_does_and_has_a_sane_range() {
        for f in FIELDS {
            assert!(!f.help.is_empty(), "{}", f.name);
            if matches!(f.kind, FieldKind::Number | FieldKind::Whole | FieldKind::Ranged | FieldKind::Out) {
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
    fn no_kind_of_rubble_is_built_in() {
        let subjects = ["rubble", "bone", "skull", "brick", "plank", "coin", "scrap"];
        let words = FIELDS
            .iter()
            .flat_map(|f| [f.name, f.group])
            .chain(ShapeType::ALL.map(|x| x.name()));
        for word in words {
            assert!(!subjects.iter().any(|x| word.contains(x)), "{word}");
        }
    }
}
