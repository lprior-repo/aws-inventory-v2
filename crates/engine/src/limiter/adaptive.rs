#[cfg(test)]
use super::{Duration, jitter_ms, retry_wait_ms, timeout};
use super::{Mutex, Notify};

#[derive(Debug)]
struct AdaptiveState {
    target: Option<usize>,
    active: usize,
    successes: u64,
    epoch: u64,
    slow_start: bool,
    throttle_ceiling: Option<usize>,
}

impl AdaptiveState {
    fn new(target: Option<usize>, slow_start: bool) -> Self {
        Self {
            target,
            active: 0,
            successes: 0,
            epoch: 0,
            slow_start,
            throttle_ceiling: None,
        }
    }

    fn try_acquire(&mut self) -> Option<u64> {
        if self.target.is_some_and(|limit| self.active >= limit) {
            return None;
        }
        self.active = self.active.saturating_add(1);
        Some(self.epoch)
    }

    fn release(&mut self) {
        self.active = self.active.saturating_sub(1);
    }

    fn throttle(&mut self, epoch: u64) {
        if self.epoch != epoch {
            return;
        }
        self.epoch = epoch.wrapping_add(1);
        let window = match self.target {
            Some(target) => target.min(self.active),
            None => self.active,
        };
        self.throttle_ceiling = Some(window);
        self.target = Some(throttle_target(window));
        self.reset_successes();
    }

    fn success(&mut self) -> bool {
        let Some(target) = self.target else {
            return false;
        };
        if self.epoch > 0 && self.throttle_ceiling.is_some_and(|ceiling| target < ceiling.saturating_sub(1)) {
            self.reset_successes();
            self.target = Some(target.saturating_add(1));
            return true;
        }
        self.successes = self.successes.saturating_add(1);
        if self.successes < super::stats::gauge(target) {
            return false;
        }
        self.reset_successes();
        self.target = Some(if self.slow_start && self.epoch == 0 {
            target.saturating_mul(2)
        } else {
            target.saturating_add(1)
        });
        true
    }

    fn reset_successes(&mut self) {
        self.successes = 0;
    }
}

#[derive(Debug)]
pub(super) struct AdaptiveConcurrency {
    state: Mutex<AdaptiveState>,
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
            state: Mutex::new(AdaptiveState::new(target, slow_start)),
            changed: Notify::new(),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, AdaptiveState> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub(super) fn throttled(&self) -> bool {
        self.state().epoch > 0
    }

    pub(super) fn target(&self) -> Option<usize> {
        self.state().target
    }

    pub(super) fn in_flight(&self) -> usize {
        self.state().active
    }

    pub(super) fn try_acquire(&self) -> Option<ConcurrencyPermit<'_>> {
        let epoch = self.state().try_acquire()?;
        Some(ConcurrencyPermit {
            controller: self,
            epoch,
        })
    }

    pub(super) fn throttle(&self, epoch: u64) {
        self.state().throttle(epoch);
    }

    pub(super) fn success(&self) {
        let grew = self.state().success();
        if grew {
            self.changed.notify_waiters();
        }
    }

    pub(super) fn reset_successes(&self) {
        self.state().reset_successes();
    }
}

impl Drop for ConcurrencyPermit<'_> {
    fn drop(&mut self) {
        self.controller.state().release();
        self.controller.changed.notify_one();
    }
}

fn throttle_target(target: usize) -> usize {
    let whole = (target / 10).saturating_mul(7);
    let fraction = (target % 10).saturating_mul(7) / 10;
    whole.saturating_add(fraction).max(1)
}

#[cfg(test)]
mod tests;
