use crate::git::{GitBranch, GitJob, GitMessage, GitReport, GitStatus, GitTone};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Runs git in one repository. Uses the machine's own git, so its logins and settings apply.
#[derive(Debug, Clone)]
pub struct GitRepo {
    root: PathBuf,
}

impl GitRepo {
    /// The repository `folder` is in; None outside of one, or without git.
    pub fn find(folder: &Path) -> Option<GitRepo> {
        let here = GitRepo { root: folder.to_path_buf() };
        let root = here.git(&["rev-parse", "--show-toplevel"]).ok()?;
        Some(GitRepo { root: PathBuf::from(root.trim()) })
    }

    pub fn run(&self, job: &GitJob) -> GitReport {
        let mut report = match job {
            GitJob::Refresh => GitReport::default(),
            GitJob::Fetch => self.fetch(),
            GitJob::Pull => self.pull(),
            GitJob::Switch(branch) => self.switch(branch),
        };
        report.status = self.status();
        report
    }

    pub fn status(&self) -> GitStatus {
        let mut status = GitStatus::default();
        match self.git(&["symbolic-ref", "--short", "-q", "HEAD"]) {
            Ok(branch) => status.branch = branch.trim().to_string(),
            Err(_) => {
                status.detached = true;
                status.branch = self
                    .git(&["rev-parse", "--short", "HEAD"])
                    .map(|x| x.trim().to_string())
                    .unwrap_or_default();
            }
        }
        // fails without an upstream, and when the upstream was deleted
        if let Ok(upstream) = self.git(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"]) {
            status.upstream = Some(upstream.trim().to_string());
            if let Ok(counts) = self.git(&["rev-list", "--left-right", "--count", "HEAD...@{upstream}"]) {
                let mut counts = counts.split_whitespace().map(|x| x.parse().unwrap_or(0));
                status.ahead = counts.next().unwrap_or(0);
                status.behind = counts.next().unwrap_or(0);
            }
        }
        status.branches = self.branches();
        status
    }

    fn branches(&self) -> Vec<GitBranch> {
        let format = "--format=%(refname)%09%(committerdate:relative)%09%(symref)";
        let text = self
            .git(&["for-each-ref", "--sort=-committerdate", format, "refs/heads", "refs/remotes"])
            .unwrap_or_default();
        let mut branches: Vec<GitBranch> = vec![];
        for line in text.lines() {
            let mut parts = line.split('\t');
            let (Some(name), Some(age), symref) = (parts.next(), parts.next(), parts.next()) else { continue };
            // origin/HEAD only points at another branch
            if symref.is_some_and(|x| !x.is_empty()) {
                continue;
            }
            let (name, remote) = if let Some(local) = name.strip_prefix("refs/heads/") {
                (local, None)
            } else if let Some((remote, name)) = name
                .strip_prefix("refs/remotes/")
                .and_then(|x| x.split_once('/'))
            {
                (name, Some(remote.to_string()))
            } else {
                continue;
            };
            branches.push(GitBranch { name: name.to_string(), remote, age: age.to_string() });
        }
        let local: Vec<String> = branches
            .iter()
            .filter(|x| x.remote.is_none())
            .map(|x| x.name.clone())
            .collect();
        branches.retain(|x| x.remote.is_none() || !local.contains(&x.name));
        branches
    }

    fn fetch(&self) -> GitReport {
        // stops a dead connection from holding the job forever
        let result = self.git(&["-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=20", "fetch"]);
        GitReport {
            message: result.as_ref().err().map(|e| fetch_problem(e)),
            fetched: result.is_ok(),
            ..GitReport::default()
        }
    }

    fn pull(&self) -> GitReport {
        let mut report = self.fetch();
        if report.message.is_some() {
            return report;
        }
        let status = self.status();
        let commits = |n: usize| if n == 1 { "1 commit".to_string() } else { format!("{n} commits") };
        report.message = Some(if status.upstream.is_none() {
            GitMessage::new(GitTone::Attention, format!("\"{}\" is only on this machine, so there is nothing to pull.", status.branch))
        } else if status.behind == 0 {
            GitMessage::new(GitTone::Info, "Nothing new to pull.")
        } else if status.ahead > 0 {
            GitMessage::new(GitTone::Attention, format!("Not pulled: you have {} of your own as well, so this needs a merge. Do it in your git tool, then come back.", commits(status.ahead)))
        } else {
            // a user's own autostash setting would hide their edits and could leave conflicts in them,
            // and git replaces ignored files without a word unless told not to
            match self.git(&["-c", "merge.autoStash=false", "merge", "--ff-only", "--no-overwrite-ignore", "@{upstream}"]) {
                Ok(_) => {
                    report.files_changed = true;
                    GitMessage::new(GitTone::Info, format!("Pulled {}.", commits(status.behind)))
                }
                Err(e) => refusal("Not pulled", "the new commits also change", &e),
            }
        });
        report
    }

    fn switch(&self, branch: &GitBranch) -> GitReport {
        let mut report = GitReport::default();
        // --no-guess: a name that is gone is an error, not a new branch
        let result = match &branch.remote {
            None => self.git(&["switch", "--no-guess", "--no-overwrite-ignore", &branch.name]),
            Some(remote) => self.git(&["switch", "--no-overwrite-ignore", "-c", &branch.name, "--track", &format!("{remote}/{}", branch.name)]),
        };
        report.message = Some(match result {
            Ok(_) => {
                report.files_changed = true;
                GitMessage::new(GitTone::Info, format!("Switched to {}.", branch.name))
            }
            Err(e) => refusal("Not switched", &format!("\"{}\" has another version of", branch.name), &e),
        });
        report
    }

    /// Stdout, or what git printed to stderr.
    fn git(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            // the messages are matched below; the prompts would wait for an answer nobody can give
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .envs(self.ssh_command(args))
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("could not run git: {e}"))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }

    /// Ssh asks for passwords on the terminal itself, which GIT_TERMINAL_PROMPT does not cover.
    fn ssh_command(&self, args: &[&str]) -> Option<(&'static str, String)> {
        if !args.contains(&"fetch") {
            return None;
        }
        let ssh = std::env::var("GIT_SSH_COMMAND")
            .ok()
            .or_else(|| {
                self.git(&["config", "core.sshCommand"])
                    .ok()
                    .map(|x| x.trim().to_string())
            })
            .unwrap_or_else(|| "ssh".to_string());
        // another program may not know the options
        let is_ssh = ssh
            .split_whitespace()
            .next()
            .is_some_and(|x| x == "ssh" || x.ends_with("/ssh"));
        is_ssh.then(|| ("GIT_SSH_COMMAND", format!("{ssh} -oBatchMode=yes -oConnectTimeout=15")))
    }
}

fn fetch_problem(error: &str) -> GitMessage {
    let has = |parts: &[&str]| parts.iter().any(|x| error.contains(x));
    let text = if has(&["Permission denied", "Authentication failed", "could not read Username", "could not read Password", "terminal prompts disabled", "Host key verification failed"]) {
        "Could not fetch: the server did not accept this machine's git login. Check that \"git fetch\" works in a terminal without asking for anything.".to_string()
    } else if has(&["Could not resolve host", "Couldn't connect", "Connection timed out", "Connection refused", "Network is unreachable", "Operation too slow"]) {
        "Could not fetch: the server could not be reached.".to_string()
    } else {
        format!("Could not fetch: {error}")
    };
    GitMessage::new(GitTone::Error, text)
}

/// Git lists the files in the way indented by a tab, under a line saying they "would be overwritten".
fn refusal(what: &str, why: &str, error: &str) -> GitMessage {
    let files: Vec<String> = error
        .lines()
        .filter_map(|line| line.strip_prefix('\t'))
        .map(|x| x.trim().to_string())
        .collect();
    if files.is_empty() || !error.contains("would be overwritten") {
        return GitMessage::new(GitTone::Error, format!("{what}: {error}"));
    }
    let count = if files.len() == 1 { "a file".to_string() } else { format!("{} files", files.len()) };
    let mut message = GitMessage::new(GitTone::Attention, format!("{what}: you have changed or added {count} that {why}. Commit or undo that first."));
    message.files = files;
    message
}
