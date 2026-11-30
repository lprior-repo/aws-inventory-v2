use super::*;

#[derive(Debug)]
pub(super) struct AdaptiveConcurrency {
    target: AtomicUsize,
    active: AtomicUsize,
    ceiling: usize,
    successes: AtomicU64,
    minimum_latency_ns: AtomicU64,
    pub(super) changed: Notify,
}

pub(super) struct ConcurrencyPermit<'a> {
    controller: &'a AdaptiveConcurrency,
}

impl AdaptiveConcurrency {
    pub(super) fn new(ceiling: usize) -> Self {
        Self {
            target: AtomicUsize::new(ceiling.min(16).max(1)),
            active: AtomicUsize::new(0),
            ceiling,
            minimum_latency_ns: AtomicU64::new(u64::MAX),
            changed: Notify::new(),
        }
    }

    pub(super) fn target(&self) -> usize {
        self.target.load(Ordering::Relaxed)
    }

    pub(super) fn try_acquire(&self) -> Option<ConcurrencyPermit<'_>> {
        for _ in 0..MAX_CONCURRENCY {
            let active = self.active.load(Ordering::Acquire);
            if active >= self.target() {
                return None;
            }
            if self
                .active
                .compare_exchange(
                    active,
                    active.saturating_add(1),
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_ok()
            {
                return Some(ConcurrencyPermit { controller: self });
            }
        }
        None
    }

    pub(super) fn feedback<T>(&self, result: &Result<T, ApiError>, elapsed: Duration) {
        if result.as_ref().err().and_then(retry_kind) == Some(RetryKind::Throttled) {
            self.reduce();
            return;
        }
        if result.is_err() {
            return;
        }
        let latency = u64::try_from(elapsed.as_nanos()).map_or(u64::MAX, |value| value);
        self.minimum_latency_ns
            .fetch_min(latency, Ordering::Relaxed);
        let minimum = self.minimum_latency_ns.load(Ordering::Relaxed);
        if minimum > 0 && latency > minimum.saturating_mul(2) {
            self.reduce();
            return;
        }
        let successes =
            self.successes
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                    Some(count.saturating_add(1))
                });
        let successes = match successes {
            Ok(previous) => previous.saturating_add(1),
            Err(current) => current,
        };
        if successes >= u64::try_from(self.target()).map_or(u64::MAX, |value| value) {
            self.increase();
            self.successes.store(0, Ordering::Relaxed);
        }
    }

    fn reduce(&self) {
        let updated = self
            .target
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |target| {
                Some(target.saturating_mul(7).saturating_div(10).max(1))
            });
        match updated {
            Ok(_) | Err(_) => {}
        }
    }

    fn increase(&self) {
        let updated = self
            .target
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |target| {
                (target < self.ceiling).then_some(target.saturating_add(1))
            });
        match updated {
            Ok(_) | Err(_) => {}
        }
    }
}

impl Drop for ConcurrencyPermit {
    fn drop(&mut self) {
        let updated =
            self.controller
                .active
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |active| {
                    Some(active.saturating_sub(1))
                });
        match updated {
            Ok(_) | Err(_) => {}
        }
        self.controller.changed.notify_one();
    }
}

pub(super) const HOLD: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Seeking {
    pub(super) current_mrps: u64,
    pub(super) floor_mrps: u64,
    pub(super) ceiling_mrps: u64,
    pub(super) hold: Option<Hold>,
    pub(super) samples: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Hold {
    pub(super) throttled_mrps: u64,
    pub(super) since: Instant,
}

impl Seeking {
    pub(super) fn new(start_rps: u32, floor_rps: u32, ceiling_rps: u32) -> Self {
        Self {
            current_mrps: u64::from(start_rps).saturating_mul(1_000),
            floor_mrps: u64::from(floor_rps).saturating_mul(1_000),
            ceiling_mrps: u64::from(ceiling_rps).saturating_mul(1_000),
            hold: None,
            samples: 0,
        }
    }

    pub(super) fn whole_rps(self) -> u32 {
        u32::try_from(self.current_mrps.saturating_div(1_000))
            .map_or(u32::MAX, |value| value)
            .max(1)
    }

    pub(super) fn interval_ns(self) -> Result<u64, ApiError> {
        let numerator = NANOS_PER_SECOND.saturating_mul(1_000);
        ceil_div(numerator, self.current_mrps)
    }

    pub(super) fn throttle(&mut self, now: Instant) {
        let before = self.current_mrps;
        self.hold = Some(Hold {
            throttled_mrps: before,
            since: now,
        });
        let cut = before.saturating_mul(7).saturating_div(10);
        self.current_mrps = cut.max(self.floor_mrps);
        self.samples = self.samples.saturating_add(1);
    }

    pub(super) fn recover(&mut self, now: Instant) {
        self.samples = self.samples.saturating_add(1);
        if let Some(hold) = self.hold
            && now.saturating_duration_since(hold.since) >= HOLD
        {
            self.hold = None;
        }
        let step = 1_000_000_u64
            .checked_div(self.current_mrps)
            .map_or(1, |value| value)
            .max(1);
        let limit = self.hold.map_or(self.ceiling_mrps, |hold| {
            let bound = hold.throttled_mrps.saturating_mul(9).saturating_div(10);
            self.ceiling_mrps.min(bound.max(self.floor_mrps))
        });
        let raised = self.current_mrps.saturating_add(step).min(limit);
        self.current_mrps = self.current_mrps.max(raised);
    }
}

#[cfg(test)]
mod tests;
