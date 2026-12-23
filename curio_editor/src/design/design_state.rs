use crate::design::{DesignEvent, DesignKeys, DesignSource, DesignSources, ImportReport, fetch, unlink};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::SystemTime;

/// The designs of the open project, and the window that lists them.
pub struct DesignState {
    pub sources: DesignSources,
    pub keys: DesignKeys,
    /// Why `design.links` could not be read. Nothing is saved over it until that is fixed.
    pub read_error: Option<String>,
    pub error: Option<String>,
    pub window_open: bool,
    /// What each design's last fetch did, by its key.
    pub results: HashMap<String, Result<ImportReport, String>>,
    /// The designs whose warnings are shown.
    pub opened: HashSet<String>,
    /// The design whose unlink button was clicked once.
    pub confirm_unlink: Option<String>,
    pub progress: String,
    // the link being added
    pub url: String,
    pub folder: String,
    pub part_only: bool,
    /// A key being typed, by its server. Gone from here once saved.
    pub typed_keys: HashMap<String, String>,
    project: String,
    // the design being fetched comes first
    queue: Vec<String>,
    // all of the last fetch
    batch: Vec<String>,
    job: Option<Receiver<DesignEvent>>,
    // the file's modified time when last read or written; the outer None means never read
    stamp: Option<Option<SystemTime>>,
}

impl DesignState {
    pub fn new(project: &str, keys: &Path) -> DesignState {
        DesignState {
            sources: DesignSources::default(),
            keys: DesignKeys::load(keys),
            read_error: None,
            error: None,
            window_open: false,
            results: HashMap::new(),
            opened: HashSet::new(),
            confirm_unlink: None,
            progress: String::new(),
            url: String::new(),
            folder: "assets/ui".to_string(),
            part_only: false,
            typed_keys: HashMap::new(),
            project: project.to_string(),
            queue: vec![],
            batch: vec![],
            job: None,
            stamp: None,
        }
    }

    /// Reads the links again if the file changed, as after a git pull.
    pub fn sync(&mut self) {
        let modified = self.modified();
        if self.project.is_empty() || self.stamp == Some(modified) {
            return;
        }
        self.stamp = Some(modified);
        match DesignSources::load(&self.project) {
            Ok(sources) => {
                self.sources = sources;
                self.read_error = None;
            }
            Err(e) => self.read_error = Some(e),
        }
    }

    fn save(&mut self) {
        if self.read_error.is_some() {
            return;
        }
        self.error = self
            .sources
            .save(&self.project)
            .err()
            .map(|e| format!("{} could not be saved: {e}", DesignSources::FILE_NAME));
        self.stamp = Some(self.modified());
    }

    fn modified(&self) -> Option<SystemTime> {
        std::fs::metadata(DesignSources::path(&self.project))
            .and_then(|m| m.modified())
            .ok()
    }

    /// Every server that has a key or needs one.
    pub fn hosts(&self) -> Vec<String> {
        let mut hosts: Vec<String> = self.keys.hosts().cloned().collect();
        hosts.extend(self.sources.designs.iter().map(|x| x.host()));
        hosts.sort();
        hosts.dedup();
        hosts
    }

    /// Saves the key typed for `host`.
    pub fn save_key(&mut self, host: &str) {
        let Some(key) = self
            .typed_keys
            .remove(host)
            .filter(|x| !x.trim().is_empty())
        else {
            return;
        };
        self.error = self.keys.set(host, Some(&key)).err();
    }

    /// Links the design in the form and fetches it.
    pub fn add(&mut self) {
        if self.read_error.is_some() || self.is_fetching() {
            return;
        }
        let source = match DesignSource::new(&self.url, &self.folder, self.part_only) {
            Ok(source) => source,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        let key = source.key();
        if self.sources.designs.iter().any(|x| x.key() == key) {
            self.error = Some("This design is linked already".to_string());
            return;
        }
        self.save_key(&source.host());
        self.sources.designs.push(source);
        self.save();
        self.url.clear();
        self.part_only = false;
        self.fetch(Some(&key));
    }

    /// Its compositions stay as ordinary files.
    pub fn remove(&mut self, key: &str) {
        self.confirm_unlink = None;
        if let Err(e) = unlink(&self.project, key) {
            self.error = Some(e);
            return;
        }
        self.sources.designs.retain(|x| x.key() != key);
        self.results.remove(key);
        self.save();
    }

    pub fn is_fetching(&self) -> bool {
        self.job.is_some()
    }

    pub fn is_fetching_design(&self, key: &str) -> bool {
        self.queue.first().is_some_and(|x| x == key)
    }

    /// Fetches one design, or all of them, on a thread of its own.
    pub fn fetch(&mut self, only: Option<&str>) {
        if self.job.is_some() {
            return;
        }
        let jobs: Vec<(DesignSource, Option<String>)> = self
            .sources
            .designs
            .iter()
            .filter(|x| only.is_none_or(|key| x.key() == key))
            .map(|x| (x.clone(), self.keys.get(&x.host()).map(str::to_string)))
            .collect();
        if jobs.is_empty() {
            return;
        }
        self.queue = jobs.iter().map(|(source, _)| source.key()).collect();
        self.batch = self.queue.clone();
        self.progress.clear();
        let (tx, rx) = std::sync::mpsc::channel();
        self.job = Some(rx);
        let project = self.project.clone();
        std::thread::spawn(move || {
            for (source, key) in jobs {
                let progress = |text: String| {
                    let _ = tx.send(DesignEvent::Progress(text));
                };
                let result = match key {
                    Some(key) => fetch(&project, &source, &key, &progress),
                    None => Err(format!("There is no key for {} on this machine yet", source.host())),
                };
                if tx
                    .send(DesignEvent::Finished(source.key(), result))
                    .is_err()
                {
                    return;
                }
            }
        });
    }

    /// Takes in what the thread did so far. Returns what to tell the user once all of it is done, and whether something failed.
    pub fn poll(&mut self) -> Option<(String, bool)> {
        let job = self.job.as_ref()?;
        let mut events = vec![];
        let done = loop {
            match job.try_recv() {
                Ok(event) => events.push(event),
                Err(TryRecvError::Empty) => break false,
                Err(TryRecvError::Disconnected) => break true,
            }
        };
        let mut renamed = false;
        for event in events {
            match event {
                DesignEvent::Progress(text) => self.progress = text,
                DesignEvent::Finished(key, result) => {
                    self.queue.retain(|x| *x != key);
                    let source = self.sources.designs.iter_mut().find(|x| x.key() == key);
                    if let (Some(source), Ok(report)) = (source, &result) {
                        if !report.name.is_empty() && source.name != report.name {
                            source.name = report.name.clone();
                            renamed = true;
                        }
                    }
                    self.results.insert(key, result);
                }
            }
        }
        if renamed {
            self.save();
        }
        if !done {
            return None;
        }
        self.job = None;
        // the thread ended without a word on these
        for key in std::mem::take(&mut self.queue) {
            self.results
                .insert(key, Err("The fetch stopped unexpectedly".to_string()));
        }
        Some(self.outcome())
    }

    fn outcome(&self) -> (String, bool) {
        let results: Vec<_> = self
            .batch
            .iter()
            .filter_map(|key| self.results.get(key))
            .collect();
        let failed = results.iter().filter(|x| x.is_err()).count();
        if failed > 0 {
            let designs = if failed == 1 { "1 design".to_string() } else { format!("{failed} designs") };
            return (format!("{designs} could not be fetched"), true);
        }
        let mut total = ImportReport::default();
        for report in results.into_iter().flatten() {
            total.added += report.added;
            total.updated += report.updated;
            total.gone.extend(report.gone.iter().cloned());
        }
        let summary = total.summary();
        (if summary.is_empty() { "Designs are up to date".to_string() } else { format!("Designs: {summary}") }, false)
    }
}
