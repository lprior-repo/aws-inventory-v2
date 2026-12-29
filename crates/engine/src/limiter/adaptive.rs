use super::*;

#[derive(Debug)]
pub(super) struct AdaptiveConcurrency {
    target: AtomicUsize,
    learned: AtomicBool,
    active: AtomicUsize,
    successes: AtomicU64,
    epoch: AtomicU64,
    slow_start: bool,
    pub(super) changed: Notify,
}

pub(super) const SERVICE_COLD_WINDOW: usize = 16;

pub(super) struct ConcurrencyPermit<'a> {
    controller: &'a AdaptiveConcurrency,
    pub(super) epoch: u64,
}

impl AdaptiveConcurrency {
    pub(super) fn new(target: Option<usize>) -> Self {
        Self::with_slow_start(target, false)
    }

    pub(super) fn service_window() -> Self {
        Self::with_slow_start(Some(SERVICE_COLD_WINDOW), true)
    }

    fn with_slow_start(target: Option<usize>, slow_start: bool) -> Self {
        Self {
            target: AtomicUsize::new(target.unwrap_or(0)),
            learned: AtomicBool::new(target.is_some()),
            active: AtomicUsize::new(0),
            successes: AtomicU64::new(0),
            epoch: AtomicU64::new(0),
            slow_start,
            changed: Notify::new(),
        }
    }

    pub(super) fn throttled(&self) -> bool {
        self.epoch.load(Ordering::Acquire) > 0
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
        let admitted = self
            .active
            .try_update(Ordering::AcqRel, Ordering::Acquire, |active| {
                (self.target().is_none_or(|target| active < target))
                    .then(|| active.saturating_add(1))
            })
            .ok();
        admitted.map(|_| {
            let epoch = self.epoch.load(Ordering::Acquire);
            ConcurrencyPermit {
                controller: self,
                epoch,
            }
        })
    }

    pub(super) fn throttle(&self, epoch: u64) {
        if self
            .epoch
            .compare_exchange(
                epoch,
                epoch.wrapping_add(1),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            return;
        }
        let in_flight = self.in_flight();
        let mut current = self.target.load(Ordering::Acquire);
        loop {
            let learned_now = self.learned.load(Ordering::Relaxed);
            let base = if learned_now {
                current.min(in_flight)
            } else {
                in_flight
            };
            let candidate = throttle_target(base);
            match self.target.compare_exchange(
                current,
                candidate,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break,
                Err(observed) => current = observed,
            }
        }
        self.learned.store(true, Ordering::Relaxed);
        self.successes.store(0, Ordering::Relaxed);
    }

    pub(super) fn success(&self) {
        let Some(target) = self.target() else {
            return;
        };
        let threshold = u64::try_from(target).unwrap_or(u64::MAX);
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
                    if self.slow_start && !self.throttled() {
                        target.saturating_mul(2)
                    } else {
                        target.saturating_add(1)
                    }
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
