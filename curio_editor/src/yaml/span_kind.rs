/// What a piece of YAML text is, for colouring it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanKind {
    Key,
    Value,
    Comment,
}
