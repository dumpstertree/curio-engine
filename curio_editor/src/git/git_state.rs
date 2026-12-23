use crate::git::{GitJob, GitMessage, GitRepo, GitReport, GitStatus};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

const FETCH_PERIOD: Duration = Duration::from_secs(600);

/// The open project's repository as the git menu shows it. Git runs on its own thread, one job at a time.
#[derive(Default)]
pub struct GitState {
    repo: Option<GitRepo>,
    /// None until the first look at the repository is done.
    pub status: Option<GitStatus>,
    pub message: Option<GitMessage>,
    pub fetched_at: Option<Instant>,
    /// Only branches whose name contains this are listed.
    pub filter: String,
    pub menu_open: bool,
    job: Option<(GitJob, Receiver<GitReport>)>,
    // counts failed tries too, so being offline does not mean trying all the time
    tried_at: Option<Instant>,
    had_focus: bool,
}

impl GitState {
    pub fn new(folder: &str) -> GitState {
        let repo = (!folder.is_empty())
            .then(|| GitRepo::find(Path::new(folder)))
            .flatten();
        GitState { repo, ..GitState::default() }
    }

    pub fn has_repo(&self) -> bool {
        self.repo.is_some()
    }

    pub fn job(&self) -> Option<&GitJob> {
        self.job.as_ref().map(|(job, _)| job)
    }

    pub fn is_changing_files(&self) -> bool {
        self.job().is_some_and(|job| job.changes_files())
    }

    /// Does nothing while another job runs.
    pub fn start(&mut self, job: GitJob) {
        let Some(repo) = self.repo.clone().filter(|_| self.job.is_none()) else { return };
        if matches!(job, GitJob::Fetch | GitJob::Pull) {
            self.tried_at = Some(Instant::now());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.job = Some((job.clone(), rx));
        std::thread::spawn(move || tx.send(repo.run(&job)).ok());
    }

    /// Takes a finished job's report and starts the regular ones. True when the project's files may have changed.
    pub fn tick(&mut self, focused: bool) -> bool {
        let mut files_changed = false;
        if let Some((job, rx)) = &self.job {
            match rx.try_recv() {
                Ok(report) => {
                    // a look at the repository has nothing to say, so what the last job said stays
                    if *job != GitJob::Refresh {
                        self.message = report.message;
                    }
                    if report.fetched {
                        self.fetched_at = Some(Instant::now());
                    }
                    self.status = Some(report.status);
                    files_changed = report.files_changed;
                    self.job = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.job = None,
            }
        }
        let came_back = focused && !self.had_focus;
        self.had_focus = focused;
        if self.tried_at.is_none_or(|at| at.elapsed() >= FETCH_PERIOD) {
            self.start(GitJob::Fetch);
        } else if came_back {
            // what was in the way may have been dealt with in a terminal meanwhile
            self.message = None;
            self.start(GitJob::Refresh);
        }
        files_changed
    }

    /// When the editor has to draw again for this to move on.
    pub fn next_tick(&self) -> Option<Duration> {
        self.repo.as_ref()?;
        if self.job.is_some() {
            return Some(Duration::from_millis(100));
        }
        Some(
            self.tried_at
                .map_or(Duration::ZERO, |at| FETCH_PERIOD.saturating_sub(at.elapsed())),
        )
    }
}
