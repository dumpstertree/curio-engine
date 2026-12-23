/// The panes a tab is split into. The one last clicked gets the accent header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Left,
    Center,
    Dock,
    Right,
}
