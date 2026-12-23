use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A blocking task can't be cancelled, so it checks this flag between steps. Dropping the guard,
/// e.g. with the future that waits for the task, sets the flag.
#[derive(Default)]
pub(super) struct StopOnDrop(Arc<AtomicBool>);

impl StopOnDrop {
    /// The flag for the blocking task.
    pub(super) fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.0)
    }
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_guard_sets_the_flag() {
        let stop = StopOnDrop::default();
        let flag = stop.flag();
        assert!(!flag.load(Ordering::Relaxed));

        drop(stop);

        assert!(flag.load(Ordering::Relaxed));
    }
}
