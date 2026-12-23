use crate::design::ImportReport;

/// What the fetching thread tells the editor.
pub enum DesignEvent {
    Progress(String),
    /// One design is done, by its key.
    Finished(String, Result<ImportReport, String>),
}
