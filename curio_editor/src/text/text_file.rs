use crate::yaml::YamlError;
use std::time::{Duration, Instant, SystemTime};

const CHECK_AFTER: Duration = Duration::from_millis(200);

/// One file as it is being edited, next to what is on disk.
pub struct TextFile {
    pub path: String,
    pub is_yaml: bool,
    pub text: String,
    /// The file could not be read, so there is nothing to edit.
    pub read_error: Option<String>,
    pub save_error: Option<String>,
    /// The first mistake in a YAML file.
    pub error: Option<YamlError>,
    /// The file's new text when something else changed it while there were unsaved changes here.
    pub theirs: Option<String>,
    saved: String,
    // the file ends its lines the Windows way, and is saved like that again
    crlf: bool,
    // the file's modified time when last read or written; the outer None means never read
    stamp: Option<Option<SystemTime>>,
    // a check waits for a pause in the typing: a long file takes a moment
    check_at: Option<Instant>,
}

impl TextFile {
    pub fn open(path: &str, is_yaml: bool) -> TextFile {
        let mut file = TextFile {
            path: path.to_string(),
            is_yaml,
            text: String::new(),
            read_error: None,
            save_error: None,
            error: None,
            theirs: None,
            saved: String::new(),
            crlf: false,
            stamp: None,
            check_at: None,
        };
        file.sync();
        file
    }

    pub fn is_unsaved(&self) -> bool {
        self.text != self.saved
    }

    /// Reads the file again if it changed on disk. Unsaved changes stay, with the file's new text in `theirs`.
    pub fn sync(&mut self) {
        let modified = self.modified();
        if self.stamp == Some(modified) {
            return;
        }
        self.stamp = Some(modified);
        let unsaved = self.is_unsaved();
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) => {
                // with unsaved changes they are now all there is, and saving brings the file back
                if unsaved {
                    self.saved.clear();
                    self.theirs = None;
                } else {
                    self.read_error = Some(e.to_string());
                }
                return;
            }
        };
        self.read_error = None;
        // only when every line ends that way: a mix is kept as it is
        self.crlf = text.contains("\r\n") && text.matches('\n').count() == text.matches("\r\n").count();
        let text = if self.crlf { text.replace("\r\n", "\n") } else { text };
        if unsaved && text != self.saved && text != self.text {
            self.theirs = Some(text);
            return;
        }
        self.theirs = None;
        if !unsaved || text == self.text {
            self.text = text.clone();
            self.error = self.find_error();
            self.check_at = None;
        }
        self.saved = text;
    }

    /// Settles a change made by something else: take the file's text, or keep the one here to save over it.
    pub fn settle(&mut self, take_theirs: bool) {
        let Some(theirs) = self.theirs.take() else { return };
        self.saved = theirs;
        if take_theirs {
            self.revert();
        }
    }

    pub fn revert(&mut self) {
        self.text = self.saved.clone();
        self.save_error = None;
        self.changed();
    }

    /// Call after `text` was edited.
    pub fn changed(&mut self) {
        self.check_at = Some(Instant::now() + CHECK_AFTER);
    }

    /// Looks for mistakes once typing paused. Returns how long until that is due.
    pub fn check(&mut self) -> Option<Duration> {
        let wait = self.check_at?.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            return Some(wait);
        }
        self.check_at = None;
        self.error = self.find_error();
        None
    }

    /// Writes the text to the file, mistakes and all. False when it was not saved: `save_error` or `theirs` says why.
    pub fn save(&mut self) -> bool {
        self.sync();
        if self.theirs.is_some() || self.read_error.is_some() {
            return false;
        }
        if !self.is_unsaved() {
            return true;
        }
        let written = if self.crlf { std::fs::write(&self.path, self.text.replace('\n', "\r\n")) } else { std::fs::write(&self.path, &self.text) };
        self.save_error = written.err().map(|e| e.to_string());
        if self.save_error.is_none() {
            self.saved = self.text.clone();
            self.stamp = Some(self.modified());
        }
        self.save_error.is_none()
    }

    fn find_error(&self) -> Option<YamlError> {
        self.is_yaml.then(|| YamlError::find(&self.text)).flatten()
    }

    fn modified(&self) -> Option<SystemTime> {
        std::fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .ok()
    }
}
