/// Which way a thing faces. The names are of the space's shapes.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Turn {
    #[default]
    Any,
    Toward(String),
    Away(String),
    DownSlope,
}
