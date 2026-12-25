#[cfg(test)]
mod tests {
    use placement_core::{Around, At, Colour, Curve, FIELDS, Field, FieldKind, Like, ListKind, MapType, Owner, Piece, PlacementFile, STARTING_POINTS, Setting, StandIn, Turn, reference};

    fn other_than_default(field: &Field) -> Setting {
        let kind = field.kind;
        let name = "a name: with # marks".to_string();
        match kind {
            FieldKind::Number => Setting::Number(0.625f32.max(field.min)),
            FieldKind::Whole => Setting::Number(7.0),
            FieldKind::Toggle => Setting::Toggle(true),
            FieldKind::Choice(names) => Setting::Text(names[names.len() - 1].to_string()),
            FieldKind::Text | FieldKind::Name(_) | FieldKind::Model => Setting::Text(name),
            FieldKind::Names(_) => Setting::Names(vec![name, "true".into(), "12".into()]),
            FieldKind::Span => Setting::Span([0.75, 1.0]),
            FieldKind::WholeSpan => Setting::Span([2.0, 9.0]),
            FieldKind::Ends => Setting::Span([1.0, 0.25]),
            FieldKind::Amounts(_) => Setting::Amounts(vec![("z".into(), 0.5), ("a".into(), 1.0)]),
            FieldKind::Needs => Setting::Needs(vec![("m".into(), [0.25, 1.0])]),
            FieldKind::Likes => Setting::Likes(vec![("m".into(), Like { at: 0.25, weight: 0.5 })]),
            FieldKind::Curve => Setting::Curve(Curve::new(&[[0.0, 1.0], [0.5, 0.25], [1.0, 0.0]])),
            FieldKind::Turn => Setting::Turn(Turn::Away(name)),
            FieldKind::At => Setting::At(At::Along(name)),
            FieldKind::Around => {
                let mut own = Piece::new(Owner::Gathered, "");
                own.set("things", Setting::Amounts(vec![("t".into(), 2.0)]));
                Setting::Around(vec![Around::Named("g".into()), Around::Own(own)])
            }
            FieldKind::Data => Setting::Data(
                [("deep".to_string(), placement_core::DataValue::from(vec![1, 2]))]
                    .into_iter()
                    .collect(),
            ),
            FieldKind::Colour => Setting::Colour(Some(Colour { rgb: [0, 18, 52] })),
        }
    }

    #[test]
    fn every_field_reads_back_as_it_was_written() {
        let mut file = PlacementFile {
            note: "two\nlines".into(),
            space: "Hills".into(),
            ..Default::default()
        };
        file.stand_ins.insert("w".into(), StandIn::Noise(4.0));
        file.stand_ins.insert("v".into(), StandIn::Value(0.5));
        let mut owners: Vec<(ListKind, Owner)> = MapType::ALL
            .map(|x| (ListKind::Maps, Owner::Map(x)))
            .to_vec();
        owners.extend([(ListKind::Rules, Owner::Rule), (ListKind::Areas, Owner::Area), (ListKind::Gathered, Owner::Gathered), (ListKind::Looks, Owner::Look)]);
        for (list, owner) in owners {
            let mut piece = Piece::new(owner, owner.word());
            for field in FIELDS.iter().filter(|x| x.takes(owner)) {
                let setting = other_than_default(field);
                assert_ne!(setting, field.setting(), "{}", field.name);
                piece.set(field.name, setting);
            }
            if owner == Owner::Rule {
                piece.name = "Shown name".into();
                piece.on = false;
            }
            file.list_mut(list).push(piece);
        }
        let (again, fixes) = PlacementFile::read(&file.write());
        assert!(fixes.is_empty(), "{fixes:?}");
        assert_eq!(again, file);
    }

    #[test]
    fn starting_points_read_back_the_same() {
        for (name, text) in STARTING_POINTS {
            let (file, fixes) = PlacementFile::read(text);
            assert!(fixes.is_empty(), "{name}: {fixes:?}");
            assert_eq!(PlacementFile::read(&file.write()), (file, vec![]), "{name}");
        }
    }

    #[test]
    fn the_docs_have_every_field() {
        let docs = include_str!("../../../../docs/placement.md").replace("\r\n", "\n");
        assert!(docs.contains(reference().trim()), "run `cargo run --release -p placement_core_tests --example reference` and put it in docs/placement.md");
    }
}
