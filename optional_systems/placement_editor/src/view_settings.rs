use crate::ColourBy;
use placement_core::Stop;

/// How the view is looked at. Kept while the editor is open, and never in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewSettings {
    pub seed: u64,
    pub in_3d: bool,
    /// The map laid over the space, and how strongly.
    pub map: Option<String>,
    pub strength: f32,
    pub colour_by: ColourBy,
    /// Colours each square by what stopped the chosen rule there.
    pub why: bool,
    /// Shows only the squares stopped by this.
    pub only: Option<Stop>,
    /// Shows the space as the rule at this place in the run found it, and what is there after it.
    pub step: Option<usize>,
    pub hidden_shapes: Vec<String>,
    /// Shows only this rule's things.
    pub alone: Option<String>,
}

impl Default for ViewSettings {
    fn default() -> ViewSettings {
        ViewSettings {
            seed: 1,
            in_3d: false,
            map: None,
            strength: 0.6,
            colour_by: ColourBy::Rule,
            why: false,
            only: None,
            step: None,
            hidden_shapes: vec![],
            alone: None,
        }
    }
}
