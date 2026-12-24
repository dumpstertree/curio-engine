use crate::design::DesignService;
use crate::{figma, penpot};
use serde::{Deserialize, Serialize};

/// One design file the project takes compositions from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignSource {
    /// The design's own name, known once it was fetched.
    #[serde(default)]
    pub name: String,
    /// The address from the browser.
    pub url: String,
    /// Where new compositions go, from the project's folder.
    pub folder: String,
    /// Take only the page or frame the address points at. Addresses nearly always point at one, so it has to be asked for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub part_only: bool,
}

impl DesignSource {
    pub fn new(url: &str, folder: &str, part_only: bool) -> Result<DesignSource, String> {
        let source = DesignSource {
            name: String::new(),
            url: url.trim().to_string(),
            folder: folder.trim().trim_matches('/').to_string(),
            part_only,
        };
        source.check()?;
        Ok(source)
    }

    /// The links come from a file others can change, so they are checked before every use too.
    pub fn check(&self) -> Result<(), String> {
        if self.file_id().is_none() {
            return Err("This is not the address of a Figma or Penpot file. Open the file in the browser and copy it from there.".to_string());
        }
        let parts: Vec<&str> = self.folder.split('/').collect();
        if parts[0] != "assets" || parts.iter().any(|x| matches!(*x, "" | "." | "..")) || self.folder.contains('\\') {
            return Err("The folder has to be in assets/, as in assets/ui".to_string());
        }
        Ok(())
    }

    pub fn service(&self) -> DesignService {
        if self.url.contains("figma.com/") {
            DesignService::Figma
        } else {
            DesignService::Penpot
        }
    }

    /// What a key is for: the server it is sent to, and never any other.
    pub fn host(&self) -> String {
        match self.service() {
            DesignService::Figma => figma::HOST.to_string(),
            DesignService::Penpot => penpot::extract_host(&self.url),
        }
    }

    pub fn file_id(&self) -> Option<String> {
        match self.service() {
            DesignService::Figma => figma::extract_file_key(&self.url),
            DesignService::Penpot => penpot::extract_file_id(&self.url),
        }
    }

    /// The page or frame in the address, whether or not only that is wanted.
    pub fn part(&self) -> Option<String> {
        match self.service() {
            DesignService::Figma => figma::extract_node_id(&self.url),
            DesignService::Penpot => penpot::query_param(&self.url, "page-id"),
        }
    }

    /// Names the design in the assets that come from it. The same for every address of the same file.
    pub fn key(&self) -> String {
        let mut key = format!("{}:{}", self.service().name().to_lowercase(), self.file_id().unwrap_or_default());
        if let Some(part) = self.part().filter(|_| self.part_only) {
            key.push_str(&format!(":{part}"));
        }
        key
    }

    pub fn title(&self) -> &str {
        if self.name.is_empty() {
            &self.url
        } else {
            &self.name
        }
    }
}
