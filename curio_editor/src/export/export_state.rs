use crate::build::{BuildMessage, BuildProgress};
use crate::export::{own_platform, platform, ExportEvent, ExportSettings, Exported, Job, Platform};
use curio_core::Project;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// The Export window, and the export that runs behind it.
#[derive(Default)]
pub struct ExportState {
    pub window_open: bool,
    /// Whether the window shows all there is to say about the last export.
    pub details_open: bool,
    pub settings: ExportSettings,
    /// The id of the platform picked in the window; empty for this computer's own.
    pub picked: String,
    /// `settings.leave_out` as it is typed, separated by commas.
    pub leave_out: String,
    /// Why the settings could not be read or saved.
    pub error: Option<String>,
    pub step: String,
    pub progress: BuildProgress,
    pub result: Option<Result<Exported, String>>,
    /// What cargo had to say, until the console takes it.
    pub messages: Vec<BuildMessage>,
    job: Option<Receiver<ExportEvent>>,
    cancelled: Arc<AtomicBool>,
}

impl ExportState {
    pub fn open(&mut self, project: &Project) {
        self.window_open = true;
        self.details_open = false;
        if self.is_running() {
            return;
        }
        self.error = None;
        match ExportSettings::read(project) {
            Ok(settings) => self.settings = settings,
            Err(e) => self.error = Some(format!("the project file could not be read: {e}")),
        }
        self.leave_out = self.settings.leave_out.join(", ");
    }

    pub fn platform(&self) -> &'static dyn Platform {
        platform(&self.picked).unwrap_or_else(own_platform)
    }

    /// Shows another platform. What was said about the last export was not about that one.
    pub fn pick(&mut self, platform: &str) {
        self.picked = platform.to_string();
        self.result = None;
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    /// The settings as they stand in the window.
    pub fn typed(&self) -> ExportSettings {
        let mut settings = self.settings.clone();
        settings.title = settings.title.trim().to_string();
        settings.version = settings.version.trim().to_string();
        settings.icon = settings.icon.trim().to_string();
        settings.leave_out = self
            .leave_out
            .split(',')
            .map(|x| {
                let path = x.trim().trim_end_matches('/');
                path.strip_prefix("assets/").unwrap_or(path).to_string()
            })
            .filter(|x| !x.is_empty())
            .collect();
        settings
    }

    /// Keeps the settings in the project and exports with them.
    pub fn start(&mut self, project: &Project) {
        if self.is_running() {
            return;
        }
        let settings = self.typed();
        self.result = None;
        self.error = settings
            .save(project)
            .err()
            .map(|e| format!("the settings could not be saved: {e}"));
        if self.error.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.job = Some(rx);
        self.step = String::new();
        self.progress = BuildProgress::default();
        self.cancelled = Arc::new(AtomicBool::new(false));
        let job = Job {
            project: project.clone(),
            settings,
            platform: self.platform(),
            events: tx,
            cancelled: self.cancelled.clone(),
        };
        std::thread::spawn(move || job.run());
    }

    /// The job ends by itself soon after.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelling(&self) -> bool {
        self.is_running() && self.cancelled.load(Ordering::SeqCst)
    }

    /// Takes in what the job did. True once when it ends.
    pub fn poll(&mut self) -> bool {
        loop {
            let Some(job) = &self.job else { return false };
            match job.try_recv() {
                Ok(ExportEvent::Step(step)) => {
                    self.step = step;
                    self.progress = BuildProgress::default();
                }
                Ok(ExportEvent::Progress(progress)) => self.progress.advance(progress),
                Ok(ExportEvent::Message(message)) => self.messages.push(message),
                Ok(ExportEvent::Done(result)) => {
                    self.job = None;
                    // the user knows that
                    self.result = (!self.cancelled.load(Ordering::SeqCst) || result.is_ok()).then_some(result);
                    return true;
                }
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    self.result = Some(Err("the export stopped unexpectedly".to_string()));
                    return true;
                }
            }
        }
    }
}

impl Drop for ExportState {
    fn drop(&mut self) {
        self.cancel();
    }
}
