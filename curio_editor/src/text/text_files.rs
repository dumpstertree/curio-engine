use crate::text::TextFile;

/// The files with unsaved changes, and the one being looked at.
#[derive(Default)]
pub struct TextFiles {
    files: Vec<TextFile>,
}

impl TextFiles {
    /// The file at `path`, up to date with the disk. Others are let go unless they have unsaved changes.
    pub fn open(&mut self, path: &str, is_yaml: bool) -> &mut TextFile {
        self.files.retain(|x| x.path == path || x.is_unsaved());
        let index = match self.files.iter().position(|x| x.path == path) {
            Some(index) => {
                self.files[index].sync();
                index
            }
            None => {
                self.files.push(TextFile::open(path, is_yaml));
                self.files.len() - 1
            }
        };
        &mut self.files[index]
    }

    pub fn unsaved(&self) -> Vec<String> {
        self.files
            .iter()
            .filter(|x| x.is_unsaved())
            .map(|x| x.path.clone())
            .collect()
    }

    /// Saves everything; false when a file could not be, which stays unsaved.
    pub fn save_all(&mut self) -> bool {
        for file in &mut self.files {
            if file.is_unsaved() {
                file.save();
            }
        }
        self.unsaved().is_empty()
    }

    /// A file or folder was renamed or moved, or deleted when `to` is None.
    pub fn moved(&mut self, from: &str, to: Option<&str>) {
        self.files.retain_mut(|file| {
            let Some(rest) = file.path.strip_prefix(from) else { return true };
            if !rest.is_empty() && !rest.starts_with('/') {
                return true;
            }
            let Some(to) = to else { return false };
            file.path = format!("{to}{rest}");
            true
        });
    }
}
