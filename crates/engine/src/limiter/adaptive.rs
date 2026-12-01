use super::*;

#[derive(Debug)]
pub(super) struct AdaptiveConcurrency {
    target: AtomicUsize,
    learned: AtomicBool,
    active: AtomicUsize,
    successes: AtomicU64,
    pub(super) changed: Notify,
}

pub(super) struct ConcurrencyPermit<'a> {
    controller: &'a AdaptiveConcurrency,
}

impl AdaptiveConcurrency {
    pub(super) fn new(target: Option<usize>) -> Self {
        Self {
            target: AtomicUsize::new(target.into_iter().sum()),
            learned: AtomicBool::new(target.is_some()),
            active: AtomicUsize::new(0),
            successes: AtomicU64::new(0),
            changed: Notify::new(),
        }
    }

    pub(super) fn target(&self) -> Option<usize> {
        self.learned
            .load(Ordering::Relaxed)
            .then(|| self.target.load(Ordering::Relaxed))
    }

    pub(super) fn in_flight(&self) -> usize {
        self.active.load(Ordering::Relaxed)
    }

    pub(super) fn try_acquire(&self) -> Option<ConcurrencyPermit<'_>> {
        self.active
            .try_update(Ordering::AcqRel, Ordering::Acquire, |active| {
                (self.target().is_none_or(|target| active < target))
                    .then(|| active.saturating_add(1))
            })
            .ok()
            .map(|_| ConcurrencyPermit { controller: self })
    }

    pub(super) fn throttle(&self) {
        let in_flight = self.in_flight();
        let target = self
            .target()
            .map_or(in_flight, |target| target.min(in_flight));
        self.target
            .store(throttle_target(target), Ordering::Relaxed);
        self.learned.store(true, Ordering::Relaxed);
        self.successes.store(0, Ordering::Relaxed);
        self.changed.notify_waiters();
    }

    pub(super) fn success(&self) {
        let Some(target) = self.target() else {
            return;
        };
        let threshold = u64::try_from(target)
            .into_iter()
            .fold(u64::MAX, |_, value| value);
        let successes = self
            .successes
            .update(Ordering::Relaxed, Ordering::Relaxed, |successes| {
                if successes.saturating_add(1) >= threshold {
                    0
                } else {
                    successes.saturating_add(1)
                }
            });
        if successes.saturating_add(1) >= threshold {
            self.target
                .update(Ordering::Relaxed, Ordering::Relaxed, |target| {
                    target.saturating_add(1)
                });
            self.changed.notify_waiters();
        }
    }

    pub(super) fn reset_successes(&self) {
        self.successes.store(0, Ordering::Relaxed);
    }
}

impl Drop for ConcurrencyPermit<'_> {
    fn drop(&mut self) {
        self.controller
            .active
            .update(Ordering::AcqRel, Ordering::Acquire, |active| {
                active.saturating_sub(1)
            });
        self.controller.changed.notify_one();
    }
}

fn throttle_target(target: usize) -> usize {
    let whole = (target / 10).saturating_mul(7);
    let fraction = (target % 10).saturating_mul(7) / 10;
    whole.saturating_add(fraction).max(1)
}
