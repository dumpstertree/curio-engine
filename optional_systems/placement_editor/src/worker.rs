use crate::{Job, News, Outcome};
use placement_core::{Filler, PlaceOptions};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

// the job waiting to be taken; a newer one takes its place
type Slot = Arc<(Mutex<Option<Job>>, Condvar)>;

/// Fills spaces off the drawing thread. A fill that has begun is finished even when a newer one waits, so the view follows
/// a long drag; only the seeds strip is given up.
pub struct Worker {
    slot: Slot,
    quit: Arc<AtomicBool>,
    strip: Arc<AtomicBool>,
    news: Receiver<News>,
    thread: Option<JoinHandle<()>>,
}

impl Default for Worker {
    fn default() -> Worker {
        let slot: Slot = Default::default();
        let quit = Arc::new(AtomicBool::new(false));
        let (sender, news) = channel();
        let thread = std::thread::spawn({
            let (slot, quit) = (slot.clone(), quit.clone());
            move || work(&slot, &quit, &sender)
        });
        Worker {
            slot,
            quit,
            strip: Default::default(),
            news,
            thread: Some(thread),
        }
    }
}

impl Worker {
    pub fn submit(&mut self, job: Job) {
        self.strip.store(true, Ordering::Relaxed);
        self.strip = job.cancel.clone();
        if let Ok(mut slot) = self.slot.0.lock() {
            *slot = Some(job);
        }
        self.slot.1.notify_one();
    }

    pub fn news(&self) -> Vec<News> {
        self.news.try_iter().collect()
    }
}

impl Drop for Worker {
    // waited for, as the plugin's code may be unloaded next
    fn drop(&mut self) {
        self.strip.store(true, Ordering::Relaxed);
        if let Ok(_slot) = self.slot.0.lock() {
            self.quit.store(true, Ordering::Relaxed);
        }
        self.slot.1.notify_one();
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

fn work(slot: &Slot, quit: &AtomicBool, news: &Sender<News>) {
    let mut filler = Filler::default();
    loop {
        let job = {
            let Ok(mut waiting) = slot.0.lock() else { return };
            loop {
                if quit.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(job) = waiting.take() {
                    break job;
                }
                waiting = match slot.1.wait(waiting) {
                    Ok(x) => x,
                    Err(_) => return,
                };
            }
        };
        let done = catch_unwind(AssertUnwindSafe(|| {
            if let Some((key, seed)) = job.main {
                if let Some(x) = fill(&mut filler, &job, key, seed, true, quit) {
                    news.send(News::Filled(x)).ok();
                }
            }
            for seed in &job.strip {
                if let Some(x) = fill(&mut filler, &job, job.key, *seed, false, &job.cancel) {
                    news.send(News::Strip(x)).ok();
                }
            }
        }));
        if done.is_err() {
            filler = Filler::default();
            news.send(News::Failed("The space could not be filled: the rules stopped with an error".to_string()))
                .ok();
        }
        news.send(News::Finished(job.key)).ok();
    }
}

fn fill(filler: &mut Filler, job: &Job, key: u64, seed: u64, report: bool, cancel: &AtomicBool) -> Option<Outcome> {
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    let start = Instant::now();
    let options = PlaceOptions { report, over: None, cancel: Some(cancel) };
    let placed = filler.fill(&job.file, &job.space, seed, &options)?;
    let maps = if report { filler.maps(&job.file, &job.space, seed) } else { Default::default() };
    Some(Outcome {
        key,
        opening: job.opening,
        seed,
        file: job.file.clone(),
        space: job.space.clone(),
        placed: Arc::new(placed),
        maps,
        seconds: start.elapsed().as_secs_f32(),
    })
}
