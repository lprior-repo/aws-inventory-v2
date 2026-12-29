use std::collections::{HashMap, hash_map::RandomState};
use std::future::Future;
use std::hash::BuildHasher;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use thiserror::Error;
use tokio::sync::{Notify, Semaphore};
use tokio::time::{Instant, sleep, sleep_until, timeout};
use tokio_util::sync::CancellationToken;

pub const MAX_ATTEMPTS: u32 = 10;
/// Throttle retries beyond `max_attempts`; an operation AWS throttles on every
/// call (for example a discontinued API) fails instead of retrying forever.
pub const MAX_THROTTLE_RETRIES: u32 = 8;
pub(crate) const MAX_DURATION_MS: u64 = 300_000;
pub const MAX_RETRY_AFTER_MS: u64 = 300_000;
pub const MAX_BUCKETS: usize = 65_536;
pub(crate) const MAX_BUCKET_KEY_BYTES: usize = 512;
const BASE_BACKOFF_MS: u64 = 100;
const MAX_ERROR_CHARS: usize = 1_024;
const HEDGE_P99_START_MS: u64 = 2_000;
const HEDGE_P99_FLOOR_MS: u64 = 200;
const HEDGE_P99_SCALE: u64 = 6_400;

#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum RetryKind {
    #[error("throttled")]
    Throttled,
    #[error("transient failure")]
    Transient,
    #[error("timeout")]
    Timeout,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetryAfter {
    Delay(Duration),
    Invalid,
    Excessive,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum ApiError {
    #[error("AWS throttled the request: {0}")]
    Throttled(String),
    #[error("transient API failure: {0}")]
    Transient(String),
    #[error("access denied: {0}")]
    Denied(String),
    #[error("permanent API failure: {0}")]
    Permanent(String),
    #[error("The system resolver returned no address for the AWS service endpoint")]
    EndpointAbsent,
    #[error("provider does not support this type: {0}")]
    UnsupportedType(String),
    #[error("API attempt timed out")]
    Timeout,
    #[error("API execution cancelled")]
    Cancelled,
    #[error("API execution budget exhausted: {0}")]
    Exhausted(String),
    #[error("API execution budget exhausted: {message}")]
    RetryExhausted { kind: RetryKind, message: String },
    #[error("service prerequisite not met: {0}")]
    Prerequisite(String),
    #[error("invalid executor configuration: {0}")]
    InvalidConfig(String),
    #[error("{kind}: {message} (server retry directive: {retry_after:?})")]
    RetryAfter {
        kind: RetryKind,
        message: String,
        retry_after: RetryAfter,
    },
    #[error("server retry directive rejected; bucket closed: {0}")]
    RetryAfterRejected(String),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RequestClass {
    Discovery,
    #[default]
    Detail,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AdmissionPolicy {
    pub class: RequestClass,
    pub throttle_spacing: Option<Duration>,
    pub pace_from_start: bool,
}

/// Optional, allocation-free phase observations for a scheduled API call.
/// Durations include cancelled waits when the caller drops an in-flight future.
pub trait ExecutionTimingObserver: Send + Sync {
    fn internal_admission(&self, elapsed: Duration);
    fn attempt_elapsed(&self, elapsed: Duration, succeeded: bool);
    fn retry_sleep(&self, elapsed: Duration);
}

enum TimingPhase {
    Admission,
    Attempt,
    RetrySleep,
}

struct TimingSample<'a> {
    observer: &'a dyn ExecutionTimingObserver,
    phase: TimingPhase,
    window: TimingWindow,
}

struct TimingWindow(Option<Instant>);

impl TimingWindow {
    fn close_at(&mut self, now: Instant) -> Option<Duration> {
        self.0
            .take()
            .map(|start| now.saturating_duration_since(start))
    }
}

impl<'a> TimingSample<'a> {
    fn new(observer: Option<&'a dyn ExecutionTimingObserver>, phase: TimingPhase) -> Option<Self> {
        observer.map(|observer| Self {
            observer,
            phase,
            window: TimingWindow(Some(Instant::now())),
        })
    }

    fn finish(mut self, succeeded: bool) {
        self.record(succeeded);
    }

    fn record(&mut self, succeeded: bool) {
        let Some(elapsed) = self.window.close_at(Instant::now()) else {
            return;
        };
        match self.phase {
            TimingPhase::Admission => self.observer.internal_admission(elapsed),
            TimingPhase::Attempt => self.observer.attempt_elapsed(elapsed, succeeded),
            TimingPhase::RetrySleep => self.observer.retry_sleep(elapsed),
        }
    }
}

impl Drop for TimingSample<'_> {
    fn drop(&mut self) {
        if self.window.0.is_some() {
            self.record(false);
        }
    }
}

#[derive(Debug)]
pub struct ApiExecutor {
    config: ExecutorConfig,
    registry: Mutex<Registry>,
    cancellation: CancellationToken,
    counters: Counters,
    jitter_seed: u64,
    nonce: AtomicU64,
    retained: Option<Arc<retained::State>>,
    hedging: bool,
    p99_ms: AtomicU64,
}

mod policy;
pub use policy::*;
mod stats;
pub use stats::*;
mod pacing;
use pacing::*;
mod bucket;
use bucket::*;
mod adaptive;
use adaptive::*;
mod admission;
pub use admission::DispatchTurn;
mod construction;
mod execution;
mod registry;
use registry::Registry;
mod retained;
pub use retained::{ExecutorQuotaState, MAX_RETAINED_QUOTA_ENTRIES, QuotaBudget};
mod retry;
use retry::*;

fn jitter_ms(seed: u64, nonce: u64, attempt: u32, ceiling_ms: u64) -> Result<u64, ApiError> {
    let cap = BASE_BACKOFF_MS
        .saturating_mul(2_u64.saturating_pow(attempt))
        .min(ceiling_ms);
    mix(seed ^ nonce ^ u64::from(attempt).rotate_left(32))
        .checked_rem(cap.saturating_add(1))
        .ok_or_else(|| ApiError::Permanent("zero internal backoff range".into()))
}

fn retry_wait_ms(now_ms: u64, deadline_ms: u64, jitter_ms: u64) -> u64 {
    deadline_ms.saturating_sub(now_ms).max(jitter_ms)
}
