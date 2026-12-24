/// A type of file the editor shows as an object with one facet that uses it.
#[derive(Debug, Clone, PartialEq)]
pub struct AssetPreview {
    /// As in `glb`.
    pub extension: String,
    pub facet: String,
    /// The facet's field that names the file.
    pub field: String,
    /// Its other fields that do not start out as the preview needs them.
    pub others: Vec<(String, String)>,
    /// First seen as a game camera that is not turned sees it, instead of from a corner.
    pub front: bool,
}

impl AssetPreview {
    pub fn new(extension: &str, facet: &str, field: &str) -> AssetPreview {
        AssetPreview {
            extension: extension.trim_start_matches('.').to_lowercase(),
            facet: facet.to_string(),
            field: field.to_string(),
            others: vec![],
            front: false,
        }
    }

    pub fn with(mut self, field: &str, value: &str) -> AssetPreview {
        self.others.push((field.to_string(), value.to_string()));
        self
    }

    pub fn from_the_front(mut self) -> AssetPreview {
        self.front = true;
        self
    }
}
