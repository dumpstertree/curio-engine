#[cfg(test)]
mod tests {
    use crate::checks::pile;
    use piles_core::{Curve, FieldDefault, FieldKind, Owner, PieceFile, PileFile, STARTING_POINTS, Setting, ShapeType, Value, fields_of};

    #[test]
    fn a_starting_point_reads_back_as_it_was() {
        for (name, text) in STARTING_POINTS {
            let first = pile(text);
            let written = first.write();
            assert_eq!(pile(&written), first, "{name}");
            assert_eq!(pile(&written).write(), written, "{name}");
        }
    }

    // some setting for `field` that is not its default
    fn other(kind: FieldKind, default: FieldDefault, min: f32, max: f32) -> Setting {
        let middle = ((min + max) * 0.5).clamp(-9.0, 9.0).round();
        match (kind, default.setting()) {
            (FieldKind::Ranged, _) => Setting::Value(Value::new(middle.max(min), 0.5, Curve::flat())),
            (FieldKind::Out, _) => Setting::Value(Value::new(middle.clamp(min, max), 0.25, Curve::new(&[[0.0, 1.0], [1.0, 0.5]]))),
            (FieldKind::Number | FieldKind::Whole, _) => Setting::Number(middle.clamp(min, max)),
            (FieldKind::Toggle, x) => Setting::Toggle(!x.toggle()),
            (FieldKind::Choice(names) | FieldKind::ChoiceOrCurve(names), _) => Setting::Text(names[names.len() - 1].to_string()),
            (FieldKind::Text, _) => Setting::Text("0x10: yes".to_string()),
            (FieldKind::Models, _) => Setting::Weights(vec![("a b.glb".to_string(), 2.5)]),
            (_, x) => x,
        }
    }

    #[test]
    fn every_field_is_written_and_read_back() {
        let mut file = PileFile::default();
        for f in fields_of(Owner::Pile).filter(|x| x.name != "format") {
            file.settings
                .insert(f.name.to_string(), other(f.kind, f.default, f.min, f.max));
        }
        for shape in ShapeType::ALL {
            let mut piece = PieceFile::new(shape.name(), shape);
            let mut parts = vec![];
            if shape == ShapeType::Parts {
                for shape in ShapeType::ALL.into_iter().filter(|x| x.is_simple()) {
                    let mut part = PieceFile::new_part(shape.name(), shape);
                    for f in fields_of(part.owner()) {
                        part.settings
                            .insert(f.name.to_string(), other(f.kind, f.default, f.min, f.max));
                    }
                    parts.push(part);
                }
            }
            for f in fields_of(piece.owner()) {
                piece
                    .settings
                    .insert(f.name.to_string(), other(f.kind, f.default, f.min, f.max));
            }
            piece.parts = parts;
            piece.on = false;
            piece.name = "A name".to_string();
            file.pieces.push(piece);
        }
        file.levels.truncate(2);
        assert_eq!(pile(&file.write()), file);
    }
}
