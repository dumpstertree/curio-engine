/// Where a rule looks for spots: every open square, or along the lines of a named shape.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum At {
    #[default]
    Anywhere,
    Along(String),
}
