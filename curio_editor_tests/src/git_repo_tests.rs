#[cfg(test)]
mod tests {
    use crate::git::{GitBranch, GitJob, GitRepo, GitTone};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use tempfile::{TempDir, tempdir};

    fn git(folder: &Path, args: &[&str]) {
        let output = Command::new("git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(folder)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    }

    fn commit(folder: &Path, file: &str, text: &str) {
        fs::write(folder.join(file), text).unwrap();
        git(folder, &["add", "."]);
        git(folder, &["commit", "-qm", text]);
    }

    fn read(folder: &Path, file: &str) -> String {
        fs::read_to_string(folder.join(file)).unwrap()
    }

    /// A server, a teammate's copy and mine, all with one commit on main.
    fn copies() -> (TempDir, PathBuf, PathBuf) {
        let dir = tempdir().unwrap();
        git(dir.path(), &["init", "-q", "--bare", "-b", "main", "server"]);
        git(dir.path(), &["clone", "-q", "server", "theirs"]);
        let theirs = dir.path().join("theirs");
        git(&theirs, &["switch", "-qc", "main"]);
        commit(&theirs, "a.txt", "one");
        git(&theirs, &["push", "-q", "-u", "origin", "main"]);
        git(dir.path(), &["clone", "-q", "server", "mine"]);
        let mine = dir.path().join("mine");
        (dir, theirs, mine)
    }

    #[test]
    fn a_folder_outside_a_repository_has_none() {
        let dir = tempdir().unwrap();
        assert!(GitRepo::find(dir.path()).is_none());
        let (_dir, _, mine) = copies();
        fs::create_dir(mine.join("game")).unwrap();
        assert_eq!(GitRepo::find(&mine.join("game")).unwrap().status().branch, "main", "found from a folder inside it");
    }

    #[test]
    fn fetch_counts_new_commits_and_pull_brings_them_in() {
        let (_dir, theirs, mine) = copies();
        let repo = GitRepo::find(&mine).unwrap();
        commit(&theirs, "a.txt", "two");
        commit(&theirs, "a.txt", "three");
        git(&theirs, &["push", "-q"]);
        assert_eq!(repo.run(&GitJob::Refresh).status.behind, 0, "looking again does not use the network");

        let fetched = repo.run(&GitJob::Fetch);
        assert!(fetched.fetched && fetched.message.is_none() && !fetched.files_changed);
        assert_eq!((fetched.status.behind, fetched.status.ahead), (2, 0));
        assert_eq!(read(&mine, "a.txt"), "one");

        let pulled = repo.run(&GitJob::Pull);
        assert_eq!(pulled.message.unwrap().text, "Pulled 2 commits.");
        assert!(pulled.files_changed);
        assert_eq!(pulled.status.behind, 0);
        assert_eq!(read(&mine, "a.txt"), "three");
        assert!(!repo.run(&GitJob::Pull).files_changed, "nothing left to pull");
    }

    #[test]
    fn edits_in_the_way_stop_a_pull_even_with_autostash_on() {
        let (_dir, theirs, mine) = copies();
        git(&mine, &["config", "merge.autoStash", "true"]);
        commit(&theirs, "a.txt", "two");
        commit(&theirs, "new.txt", "theirs");
        git(&theirs, &["push", "-q"]);
        fs::write(mine.join("a.txt"), "my edit").unwrap();

        let repo = GitRepo::find(&mine).unwrap();
        let report = repo.run(&GitJob::Pull);
        let message = report.message.unwrap();
        assert_eq!(message.tone, GitTone::Attention);
        assert_eq!(message.files, vec!["a.txt"]);
        assert!(!report.files_changed);
        assert_eq!(read(&mine, "a.txt"), "my edit");

        git(&mine, &["checkout", "-q", "a.txt"]);
        fs::write(mine.join("new.txt"), "mine").unwrap();
        assert_eq!(repo.run(&GitJob::Pull).message.unwrap().files, vec!["new.txt"], "a new file counts too");
        assert_eq!(read(&mine, "new.txt"), "mine");
    }

    #[test]
    fn ignored_files_are_not_replaced() {
        let (_dir, theirs, mine) = copies();
        git(&theirs, &["switch", "-qc", "other"]);
        commit(&theirs, "local.cfg", "theirs");
        git(&theirs, &["push", "-q", "-u", "origin", "other"]);
        git(&theirs, &["push", "-q", "origin", "other:main"]);
        fs::write(mine.join(".git/info/exclude"), "local.cfg").unwrap();
        fs::write(mine.join("local.cfg"), "mine").unwrap();
        let repo = GitRepo::find(&mine).unwrap();
        assert!(!repo.run(&GitJob::Pull).files_changed);
        let other = GitBranch {
            name: "other".to_string(),
            remote: Some("origin".to_string()),
            age: String::new(),
        };
        assert!(!repo.run(&GitJob::Switch(other)).files_changed);
        assert_eq!(read(&mine, "local.cfg"), "mine");
    }

    #[test]
    fn edits_elsewhere_are_kept_through_a_pull() {
        let (_dir, theirs, mine) = copies();
        commit(&theirs, "b.txt", "theirs");
        git(&theirs, &["push", "-q"]);
        fs::write(mine.join("a.txt"), "my edit").unwrap();
        assert!(
            GitRepo::find(&mine)
                .unwrap()
                .run(&GitJob::Pull)
                .files_changed
        );
        assert_eq!((read(&mine, "a.txt").as_str(), read(&mine, "b.txt").as_str()), ("my edit", "theirs"));
    }

    #[test]
    fn a_pull_that_needs_a_merge_is_refused() {
        let (_dir, theirs, mine) = copies();
        commit(&theirs, "b.txt", "theirs");
        git(&theirs, &["push", "-q"]);
        commit(&mine, "c.txt", "mine");
        let report = GitRepo::find(&mine).unwrap().run(&GitJob::Pull);
        assert!(
            report
                .message
                .unwrap()
                .text
                .contains("1 commit of your own")
        );
        assert_eq!((report.status.ahead, report.status.behind), (1, 1));
        assert!(!mine.join("b.txt").exists() && !mine.join(".git/MERGE_HEAD").exists());
    }

    #[test]
    fn branches_can_be_switched_to_from_here_and_from_the_server() {
        let (_dir, theirs, mine) = copies();
        git(&theirs, &["switch", "-qc", "feature/art"]);
        commit(&theirs, "a.txt", "art");
        git(&theirs, &["push", "-q", "-u", "origin", "feature/art"]);
        let repo = GitRepo::find(&mine).unwrap();
        let branches = repo.run(&GitJob::Fetch).status.branches;
        assert_eq!(branches.len(), 2, "origin/HEAD and origin/main are left out: {branches:?}");
        let art = branches
            .iter()
            .find(|x| x.name == "feature/art")
            .unwrap()
            .clone();
        assert_eq!(art.remote.as_deref(), Some("origin"));

        let report = repo.run(&GitJob::Switch(art));
        assert!(report.files_changed, "{:?}", report.message);
        assert_eq!(report.status.branch, "feature/art");
        assert_eq!(report.status.upstream.as_deref(), Some("origin/feature/art"));
        assert!(report.status.branches.iter().all(|x| x.remote.is_none()));
        assert_eq!(read(&mine, "a.txt"), "art");

        fs::write(mine.join("a.txt"), "my edit").unwrap();
        let main = GitBranch {
            name: "main".to_string(),
            remote: None,
            age: String::new(),
        };
        let refused = repo.run(&GitJob::Switch(main));
        assert_eq!(refused.message.unwrap().files, vec!["a.txt"]);
        assert_eq!(refused.status.branch, "feature/art");
        assert_eq!(read(&mine, "a.txt"), "my edit");

        let gone = GitBranch {
            name: "nope".to_string(),
            remote: None,
            age: String::new(),
        };
        assert_eq!(repo.run(&GitJob::Switch(gone)).message.unwrap().tone, GitTone::Error);
    }

    #[test]
    fn a_local_branch_and_a_missing_server_are_explained() {
        let (dir, _, mine) = copies();
        let repo = GitRepo::find(&mine).unwrap();
        git(&mine, &["switch", "-qc", "local"]);
        let report = repo.run(&GitJob::Pull);
        assert!(
            report
                .message
                .unwrap()
                .text
                .contains("only on this machine")
        );
        fs::rename(dir.path().join("server"), dir.path().join("moved")).unwrap();
        let failed = repo.run(&GitJob::Fetch);
        assert_eq!(failed.message.unwrap().tone, GitTone::Error);
        assert!(!failed.fetched);
        assert_eq!(failed.status.branch, "local", "the rest still shows");
    }
}
