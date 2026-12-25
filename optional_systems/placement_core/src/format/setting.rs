use crate::{Around, At, Colour, Curve, Data, FieldKind, Like, NameKind, Turn, field};

/// The value of one field as the file has it. Named values keep the order they were written in.
#[derive(Debug, Clone, PartialEq)]
pub enum Setting {
    Number(f32),
    Toggle(bool),
    Text(String),
    Names(Vec<String>),
    Span([f32; 2]),
    Amounts(Vec<(String, f32)>),
    Needs(Vec<(String, [f32; 2])>),
    Likes(Vec<(String, Like)>),
    Curve(Curve),
    Turn(Turn),
    At(At),
    Around(Vec<Around>),
    Data(Data),
    /// None picks one from the thing's name.
    Colour(Option<Colour>),
}

impl Setting {
    pub fn number(&self) -> f32 {
        match self {
            Setting::Number(x) => *x,
            _ => 0.0,
        }
    }

    pub fn toggle(&self) -> bool {
        matches!(self, Setting::Toggle(true))
    }

    pub fn text(&self) -> &str {
        match self {
            Setting::Text(x) => x,
            _ => "",
        }
    }

    pub fn span(&self) -> [f32; 2] {
        match self {
            Setting::Span(x) => *x,
            _ => [0.0; 2],
        }
    }

    pub fn names(&self) -> Vec<String> {
        match self {
            Setting::Names(x) => x.clone(),
            _ => vec![],
        }
    }

    pub fn amounts(&self) -> Vec<(String, f32)> {
        match self {
            Setting::Amounts(x) => x.clone(),
            _ => vec![],
        }
    }

    pub fn needs(&self) -> Vec<(String, [f32; 2])> {
        match self {
            Setting::Needs(x) => x.clone(),
            _ => vec![],
        }
    }

    /// Every name in it and what it is the name of, for renaming and for finding what uses a name.
    pub fn each_name(&mut self, kind: FieldKind, found: &mut dyn FnMut(NameKind, &mut String)) {
        match (kind, self) {
            (FieldKind::Name(of), Setting::Text(x)) if !x.is_empty() => found(of, x),
            (FieldKind::Names(of), Setting::Names(list)) => list.iter_mut().for_each(|x| found(of, x)),
            (FieldKind::Amounts(of), Setting::Amounts(list)) => list.iter_mut().for_each(|x| found(of, &mut x.0)),
            (_, Setting::Needs(list)) => list.iter_mut().for_each(|x| found(NameKind::Map, &mut x.0)),
            (_, Setting::Likes(list)) => list.iter_mut().for_each(|x| found(NameKind::Map, &mut x.0)),
            (_, Setting::Turn(Turn::Toward(x) | Turn::Away(x)) | Setting::At(At::Along(x))) if !x.is_empty() => found(NameKind::Shape, x),
            (_, Setting::Around(list)) => {
                for around in list {
                    match around {
                        Around::Named(x) => found(NameKind::Gathered, x),
                        Around::Own(piece) => {
                            for (name, setting) in &mut piece.settings {
                                if let Some(field) = field(name, piece.owner) {
                                    setting.each_name(field.kind, found);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
