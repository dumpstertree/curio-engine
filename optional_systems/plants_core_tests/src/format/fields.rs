#[cfg(test)]
mod tests {
    use plants_core::{FIELDS, FieldKind, LayerType, field, fields_of};

    // every field the request names, by where it is set
    const PLANT: &[&str] = &[
        "format",
        "name",
        "note",
        "scale",
        "seeds",
        "sun",
        "max_triangles",
        "crown.outline",
        "crown.drawn",
        "crown.height",
        "crown.width",
        "crown.base",
        "crown.lean",
        "crown.how",
        "crown.strength",
        "crown.hollow",
        "crown.gaps",
        "age",
        "leafiness",
        "health",
        "season",
        "moss",
        "bark.style",
        "bark.colours",
        "bark.tip_colours",
        "bark.scale",
        "bark.contrast",
        "bark.moss",
        "bark.moss_side",
        "leaf.colours",
        "leaf.season_colours",
        "leaf.vary",
        "leaf.inside_dark",
        "leaf.top_light",
        "leaf.soft_light",
        "ground_colour",
        "ground_blend",
        "tint",
        "tint_amount",
        "sway",
        "branch_sway",
        "flutter",
        "stiff",
        "wind",
        "variation",
        "variation_size",
        "bark.sheen",
        "level_fade",
        "flat_from",
    ];
    const PLACED: &[&str] = &["count_by", "count", "from", "to", "arrange", "per_whorl", "roll", "side", "chance", "at_tip", "reseed"];
    const STEM: &[&str] = &[
        "length",
        "width",
        "taper",
        "bend",
        "gravity",
        "to_light",
        "wander",
        "wander_size",
        "kink",
        "twist",
        "fork_chance",
        "fork_from",
        "fork_angle",
        "fork_levels",
        "break_chance",
        "break_at",
        "break_rough",
        "sides",
        "segments",
        "lumps",
        "lump_size",
        "knots",
        "flat_shaded",
    ];

    #[test]
    fn every_field_of_the_request_is_in_the_format() {
        for name in PLANT {
            assert!(field(name, None).is_some(), "{name}");
        }
        for kind in [LayerType::Branch, LayerType::Root, LayerType::Leaf, LayerType::Cluster, LayerType::Frond, LayerType::Bloom, LayerType::Mesh] {
            for name in PLACED {
                assert!(field(name, Some(kind)).is_some(), "{name} on {kind:?}");
            }
        }
        for kind in [LayerType::Trunk, LayerType::Branch, LayerType::Root, LayerType::Frond, LayerType::Climber] {
            for name in STEM {
                assert!(field(name, Some(kind)).is_some(), "{name} on {kind:?}");
            }
        }
        let own = [
            (LayerType::Trunk, &["stems", "spread", "flare", "flare_height", "flare_lobes"][..]),
            (LayerType::Branch, &["length_by", "angle", "join"]),
            (LayerType::Root, &["hug_ground", "sink", "arch"]),
            (LayerType::Climber, &["climb", "reach", "shoots", "shoot_angle", "shoot_levels", "cling", "corners", "floor_reach", "ceiling_reach", "cover", "hang"]),
            (LayerType::Leaf, &["size", "wide", "outline", "widest", "fold", "curl", "stalk", "angle", "to_light", "droop", "two_sided"]),
            (LayerType::Cluster, &["form", "size", "picture", "leaves", "contrast", "pixels", "cards", "bulge", "trim", "angle", "to_light", "droop"]),
            (LayerType::Frond, &["blade", "leaflets", "leaflet_size", "leaflet_wide", "blade_width", "split"]),
            (LayerType::Bloom, &["form", "size", "petals", "petal_wide", "cup", "colours", "heart", "upright"]),
            (LayerType::Mesh, &["model", "model_scale", "upright"]),
        ];
        for (kind, names) in own {
            for name in names {
                assert!(field(name, Some(kind)).is_some(), "{name} on {kind:?}");
            }
        }
    }

    #[test]
    fn every_field_says_what_it_does_and_has_a_sane_range() {
        for f in FIELDS {
            assert!(!f.help.is_empty(), "{}", f.name);
            if matches!(f.kind, FieldKind::Number | FieldKind::Whole | FieldKind::Ranged | FieldKind::Placed | FieldKind::Along) {
                assert!(f.min <= f.max, "{}", f.name);
                let default = f.default.setting().number();
                assert!(default >= f.min && default <= f.max, "{} default {default}", f.name);
            }
        }
    }

    #[test]
    fn no_layer_type_has_one_field_twice() {
        for kind in LayerType::ALL.into_iter().map(Some).chain([None]) {
            let names: Vec<&str> = fields_of(kind).map(|x| x.name).collect();
            for name in &names {
                assert_eq!(names.iter().filter(|x| *x == name).count(), 1, "{name} on {kind:?}");
            }
        }
    }
}
