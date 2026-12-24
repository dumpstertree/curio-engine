use crate::build::{BuildMessage, CargoReader};
use crate::export::ExportEvent;
use crate::log_level::LogLevel;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

/// Runs `cargo build` in `folder` until it ends or `cancelled` is set. Returns the programs it built.
pub fn cargo_build(folder: &Path, args: &[String], events: &Sender<ExportEvent>, cancelled: &AtomicBool) -> Result<Vec<PathBuf>, String> {
    let mut child = Command::new("cargo")
        .arg("build")
        .args(args)
        .arg("--message-format=json")
        .current_dir(folder)
        // cargo leaves its progress bar out when it does not write to a terminal
        .env("CARGO_TERM_PROGRESS_WHEN", "always")
        .env("CARGO_TERM_PROGRESS_WIDTH", "100")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run cargo: {e}"))?;

    // both are read at once: cargo stops when either pipe fills up
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let tx = events.clone();
    let programs = std::thread::spawn(move || {
        let lines = stdout
            .into_iter()
            .flat_map(|x| BufReader::new(x).lines().map_while(Result::ok));
        let mut programs = vec![];
        for line in lines {
            // warnings were there when the game was played in the editor, an export only adds what stops it
            if let Some(message) = BuildMessage::from_json(&line).filter(|x| x.level == LogLevel::Error) {
                tx.send(ExportEvent::Message(message)).ok();
            }
            programs.extend(program(&line));
        }
        programs
    });
    let tx = events.clone();
    let progress = std::thread::spawn(move || {
        let Some(stderr) = stderr else { return };
        CargoReader::follow(stderr, |messages, progress| {
            for message in messages.into_iter().filter(|x| x.level == LogLevel::Error) {
                tx.send(ExportEvent::Message(message)).ok();
            }
            if let Some(progress) = progress {
                tx.send(ExportEvent::Progress(progress)).ok();
            }
        });
    });

    let status = loop {
        if cancelled.load(Ordering::SeqCst) {
            child.kill().ok();
            child.wait().ok();
            return Err("Cancelled".to_string());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(e) => return Err(format!("cargo: {e}")),
        }
    };
    progress.join().ok();
    let programs = programs.join().unwrap_or_default();
    status
        .success()
        .then_some(programs)
        .ok_or("it did not build: see the console".to_string())
}

fn program(line: &str) -> Option<PathBuf> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    value["executable"].as_str().map(PathBuf::from)
}
