#[cfg(test)]
mod tests {
    use curio_core::{Logger, Severity};
    use std::thread;

    #[test]
    fn threads_logging_at_once_keep_every_line() {
        let logger = Logger::new(Severity::Info);
        let drained_while_logging = thread::scope(|scope| {
            for source_id in 0..8 {
                let logger = &logger;
                scope.spawn(move || {
                    for line in 0..200 {
                        logger.log(source_id, Severity::Info, &format!("thread {source_id} line {line}"));
                    }
                });
            }
            // drain while the others are still pushing
            let logger = &logger;
            scope
                .spawn(move || (0..50).map(|_| logger.drain().len()).sum::<usize>())
                .join()
                .unwrap()
        });
        assert_eq!(drained_while_logging + logger.drain().len(), 8 * 200, "no line may be lost or duplicated");
        assert!(logger.drain().is_empty(), "drain must empty the buffer");
    }

    #[test]
    fn lines_below_the_log_level_are_dropped() {
        let logger = Logger::new(Severity::Warning);
        logger.log(1, Severity::Info, "quiet");
        logger.log(1, Severity::Error, "loud");
        let entries = logger.drain();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].1.contains("loud"));
    }
}
