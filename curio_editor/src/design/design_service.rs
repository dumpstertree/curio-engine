/// Where a design lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignService {
    Figma,
    Penpot,
}

impl DesignService {
    pub fn name(self) -> &'static str {
        match self {
            DesignService::Figma => "Figma",
            DesignService::Penpot => "Penpot",
        }
    }

    /// Where a person gets a key.
    pub fn key_help(self) -> &'static str {
        match self {
            DesignService::Figma => "In Figma: Settings, Security, Personal access tokens. It needs to read file content.",
            DesignService::Penpot => "In Penpot: Your account, Access tokens.",
        }
    }
}
