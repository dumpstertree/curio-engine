//! What the text editor knows of YAML: its colours, its mistakes and its indents. Nothing here draws.
pub mod lines;
mod span_kind;
mod spans;
mod yaml_error;

pub use span_kind::SpanKind;
pub use spans::Spans;
pub use yaml_error::YamlError;
