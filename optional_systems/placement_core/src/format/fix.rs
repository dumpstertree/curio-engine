/// Something in a file or a space that was out of range or could not be read, and what was done instead.
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    /// Where, as in `rules/ferns/spacing`, or empty for the whole file.
    pub at: String,
    pub what: String,
}

impl Fix {
    pub fn new(at: &str, what: impl Into<String>) -> Fix {
        Fix { at: at.to_string(), what: what.into() }
    }
}

impl std::fmt::Display for Fix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.at.is_empty() { write!(f, "{}", self.what) } else { write!(f, "{}: {}", self.at, self.what) }
    }
}
