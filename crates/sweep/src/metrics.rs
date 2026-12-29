mod process;
#[cfg(test)]
mod tests;
use crate::lookup::{Key, Map, Owned};
use std::cmp::{Ordering as Comparison, Reverse};
use std::collections::BinaryHeap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use crate::execution::availability::KnownAbsentEndpoints;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SweepMetrics {
    pub bootstrap_ms: u64,
    pub seed_ms: u64,
    pub drain_ms: u64,
    pub api_attempts: u64,
    pub api_retries: u64,
    pub api_throttles: u64,
    pub requests_sent: Option<u64>,
    pub bytes_read: Option<u64>,
    pub request_errors: Option<u64>,
    /// Network timeouts returned by the connector, counted per attempt.
    pub network_timeouts: Option<u64>,
    pub dns_deadlines: Option<u64>,
    pub tcp_deadlines: Option<u64>,
    pub tls_deadlines: Option<u64>,
    pub connection_admission_wait_ns: Option<u64>,
    pub handshake_p99_ns: Option<u64>,
    pub dns_p99_ns: Option<u64>,
    pub dns_max_ns: Option<u64>,
    pub tcp_p99_ns: Option<u64>,
    pub tcp_max_ns: Option<u64>,
    pub tls_p99_ns: Option<u64>,
    pub tls_max_ns: Option<u64>,
    pub connections_opened: Option<u64>,
    pub connections_closed: Option<u64>,
    pub capacity_evictions: Option<u64>,
    pub idle_gaps: Option<u64>,
    pub idle_gaps_over_timeout: Option<u64>,
    pub idle_gap_reconnects: Option<u64>,
    pub idle_gap_reconnect_rate_ppm: Option<u64>,
    pub requests_reused: Option<u64>,
    pub http2_requests: Option<u64>,
    pub handshake_ns: Option<u64>,
    pub dns_ns: Option<u64>,
    pub tcp_ns: Option<u64>,
    pub tls_ns: Option<u64>,
    pub hosts: Option<u64>,
    pub pages: u64,
    pub decode_ns: u64,
    pub store_commit_ns: u64,
    pub store_commits: u64,
    pub claims: u64,
    pub claim_calls: u64,
    pub claim_empty: u64,
    pub claim_reserve_ns: u64,
    pub claim_store_ns: u64,
    pub cpu_user_ms: u64,
    pub cpu_system_ms: u64,
    pub peak_rss_kb: u64,
    pub process_metrics_available: bool,
    pub progress_dropped: u64,
    pub child_requests_skipped: u64,
    pub endpoint_absent_scopes: u64,
    /// All excluded roots, including retired services, before any collection attempts.
    pub unavailable_root_scopes: u64,
    /// Planned root scopes retained as unavailable after an AWS service shutdown.
    pub retired_service_roots: std::collections::BTreeMap<&'static str, u64>,

    pub phase_timing: Option<SweepPhaseTiming>,
    pub slowest_scopes: Vec<SlowScopeMetric>,
    pub phase_histograms: Vec<PhaseHistogramMetric>,
    pub endpoint_phase_histograms: Vec<inventory_sdk_runtime::EndpointPhaseHistogram>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SweepPhaseTiming {
    pub catalog_loaded_ms: u64,
    pub first_aws_request_ms: Option<u64>,
    pub last_aws_response_ms: Option<u64>,
    pub final_commit_ms: Option<u64>,
    pub exit_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum PhaseKind {
    Queue,
    InternalAdmission,
    AttemptSuccess,
    AttemptFailure,
    RetrySleep,
    StoreCommitSuccess,
    StoreCommitFailure,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhaseHistogramMetric {
    pub service: String,
    pub operation: String,
    pub region: String,
    pub phase: String,
    pub samples: u64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

#[derive(Clone, Copy)]
struct PhaseTotals {
    samples: u64,
    max_ns: u64,
    buckets: [u64; 64],
}

impl Default for PhaseTotals {
    fn default() -> Self {
        Self {
            samples: 0,
            max_ns: 0,
            buckets: [0; 64],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlowScopeMetric {
    pub service: String,
    pub operation: String,
    pub region: String,
    pub wall_ns: u64,
    pub pages: u64,
    pub retries: u64,
}

#[derive(Default)]
struct ScopeTotals {
    wall_ns: u64,
    pages: u64,
    retries: u64,
    phases: [PhaseTotals; 7],
}

type ScopeCalls = [Mutex<Map<ScopeTotals>>; 16];

const PHASE_NOT_RECORDED: u64 = u64::MAX;

struct PhaseInstants {
    started: Instant,
    catalog_loaded_ms: u64,
    first_aws_request_ms: AtomicU64,
    last_aws_response_ms: AtomicU64,
    final_commit_ms: AtomicU64,
    exit_ms: AtomicU64,
}

#[derive(Eq, PartialEq)]
struct HeapScope {
    wall_ns: u64,
    key: Owned,
    pages: u64,
    retries: u64,
}

impl Ord for HeapScope {
    fn cmp(&self, other: &Self) -> Comparison {
        self.wall_ns
            .cmp(&other.wall_ns)
            .then_with(|| self.key.cmp(&other.key))
            .then_with(|| self.pages.cmp(&other.pages))
            .then_with(|| self.retries.cmp(&other.retries))
    }
}

impl PartialOrd for HeapScope {
    fn partial_cmp(&self, other: &Self) -> Option<Comparison> {
        Some(self.cmp(other))
    }
}

const SLOW_SCOPE_LIMIT: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MetricsState {
    pub(crate) decode_ns: u64,
    pub(crate) store_commit_ns: u64,
    pub(crate) store_commits: u64,
    pub(crate) claims: u64,
    pub(crate) claim_calls: u64,
    pub(crate) claim_empty: u64,
    pub(crate) claim_reserve_ns: u64,
    pub(crate) claim_store_ns: u64,
    pub(crate) child_requests_skipped: u64,
}

#[allow(dead_code)]
impl MetricsState {
    pub(crate) fn record_decoded(&mut self, duration: std::time::Duration) {
        self.decode_ns = self.decode_ns.saturating_add(duration_ns(duration));
    }

    pub(crate) fn record_commit(&mut self, duration: std::time::Duration, succeeded: bool) {
        self.store_commit_ns = self.store_commit_ns.saturating_add(duration_ns(duration));
        if succeeded {
            self.store_commits = self.store_commits.saturating_add(1);
        }
    }

    pub(crate) fn record_claim(
        &mut self,
        leases: u64,
        reserve: std::time::Duration,
        store: std::time::Duration,
        empty: bool,
    ) {
        self.claims = self.claims.saturating_add(leases);
        self.claim_calls = self.claim_calls.saturating_add(1);
        self.claim_empty = self.claim_empty.saturating_add(u64::from(empty));
        self.claim_reserve_ns = self.claim_reserve_ns.saturating_add(duration_ns(reserve));
        self.claim_store_ns = self.claim_store_ns.saturating_add(duration_ns(store));
    }

    pub(crate) fn record_skipped_children(&mut self, count: u64) {
        self.child_requests_skipped = self.child_requests_skipped.saturating_add(count);
    }

    fn publish(&self, metrics: &mut SweepMetrics) {
        metrics.decode_ns = self.decode_ns;
        metrics.store_commit_ns = self.store_commit_ns;
        metrics.store_commits = self.store_commits;
        metrics.pages = self.store_commits;
        metrics.claims = self.claims;
        metrics.claim_calls = self.claim_calls;
        metrics.claim_empty = self.claim_empty;
        metrics.claim_reserve_ns = self.claim_reserve_ns;
        metrics.claim_store_ns = self.claim_store_ns;
        metrics.child_requests_skipped = self.child_requests_skipped;
    }
}

#[derive(Default)]
pub(crate) struct Accumulators {
    decode_ns: AtomicU64,
    store_commit_ns: AtomicU64,
    store_commits: AtomicU64,
    claims: AtomicU64,
    claim_calls: AtomicU64,
    claim_empty: AtomicU64,
    claim_reserve_ns: AtomicU64,
    claim_store_ns: AtomicU64,
    child_requests_skipped: AtomicU64,
    scope_calls: ScopeCalls,
    phases: OnceLock<PhaseInstants>,
    pub(crate) known_absent_endpoints: KnownAbsentEndpoints,
    pub(crate) attempts: Option<std::sync::Arc<crate::AttemptedOperations>>,
}

impl Accumulators {
    pub(crate) fn record_scope_phase(
        &self,
        service: &str,
        operation: &str,
        region: &str,
        phase: PhaseKind,
        elapsed_ns: u64,
    ) {
        let key = Key(service, operation, region);
        let shard = phase_shard(service, operation, region);
        let Some(calls) = self.scope_calls.get(shard) else {
            return;
        };
        let mut calls = lock(calls);
        let totals = match calls.entry_ref(&key) {
            hashbrown::hash_map::EntryRef::Occupied(entry) => entry.into_mut(),
            hashbrown::hash_map::EntryRef::Vacant(entry) => {
                entry.insert_with_key(Owned::from(&key), ScopeTotals::default())
            }
        };
        let Some(totals) = totals.phases.get_mut(phase_index(phase)) else {
            return;
        };
        let bucket = phase_bucket(elapsed_ns);
        totals.samples = totals.samples.saturating_add(1);
        totals.max_ns = totals.max_ns.max(elapsed_ns);
        if let Some(count) = totals.buckets.get_mut(bucket) {
            *count = count.saturating_add(1);
        }
    }

    pub(crate) fn begin_collection(&self, catalog_loaded_ms: u64, phase_origin: Option<Instant>) {
        self.phases.get_or_init(|| PhaseInstants {
            started: match phase_origin {
                Some(origin) => origin,
                None => Instant::now(),
            },
            catalog_loaded_ms,
            first_aws_request_ms: AtomicU64::new(PHASE_NOT_RECORDED),
            last_aws_response_ms: AtomicU64::new(PHASE_NOT_RECORDED),
            final_commit_ms: AtomicU64::new(PHASE_NOT_RECORDED),
            exit_ms: AtomicU64::new(PHASE_NOT_RECORDED),
        });
    }

    /// Diagnostic events and CLI startup share one monotonic origin.
    pub(crate) fn offset_us(&self, at: Instant) -> Option<u64> {
        let elapsed = at.checked_duration_since(self.phases.get()?.started)?;
        u64::try_from(elapsed.as_micros()).ok()
    }

    pub(crate) fn first_aws_request(&self) {
        if let Some(phases) = self.phases.get() {
            phases
                .first_aws_request_ms
                .fetch_min(phase_elapsed_ms(phases.started), Ordering::Relaxed);
        }
    }

    pub(crate) fn aws_response(&self) {
        if let Some(phases) = self.phases.get() {
            record_latest(
                &phases.last_aws_response_ms,
                phase_elapsed_ms(phases.started),
            );
        }
    }

    pub(crate) fn finished(&self) {
        if let Some(phases) = self.phases.get() {
            phases
                .exit_ms
                .store(phase_elapsed_ms(phases.started), Ordering::Relaxed);
        }
    }

    pub(crate) fn record_scope_call(
        &self,
        service: &str,
        operation: &str,
        region: &str,
        wall_ns: u64,
        pages: u64,
        retries: u64,
    ) {
        let key = Key(service, operation, region);
        // Split by operation and region without allocating a composite key.
        let index = phase_shard(service, operation, region);
        let Some(shard) = self.scope_calls.get(index) else {
            return;
        };
        let mut calls = lock(shard);
        let totals = match calls.entry_ref(&key) {
            hashbrown::hash_map::EntryRef::Occupied(entry) => entry.into_mut(),
            hashbrown::hash_map::EntryRef::Vacant(entry) => {
                entry.insert_with_key(Owned::from(&key), ScopeTotals::default())
            }
        };
        totals.wall_ns = totals.wall_ns.saturating_add(wall_ns);
        totals.pages = totals.pages.saturating_add(pages);
        totals.retries = totals.retries.saturating_add(retries);
    }

    pub(crate) fn decoded(&self, started: Instant) {
        add(&self.decode_ns, bounded(started.elapsed().as_nanos()));
    }

    pub(crate) fn committed(&self, started: Instant, succeeded: bool) {
        add(&self.store_commit_ns, bounded(started.elapsed().as_nanos()));
        if succeeded {
            add(&self.store_commits, 1);
            self.durable_acknowledgement();
        }
    }

    pub(crate) fn committed_scope(
        &self,
        service: &str,
        operation: &str,
        region: &str,
        started: Instant,
        succeeded: bool,
    ) {
        self.committed(started, succeeded);
        self.record_scope_phase(
            service,
            operation,
            region,
            if succeeded {
                PhaseKind::StoreCommitSuccess
            } else {
                PhaseKind::StoreCommitFailure
            },
            bounded(started.elapsed().as_nanos()),
        );
    }

    pub(crate) fn durable_acknowledgement(&self) {
        if let Some(phases) = self.phases.get() {
            record_latest(&phases.final_commit_ms, phase_elapsed_ms(phases.started));
        }
    }

    pub(crate) fn claimed(&self, leases: usize) {
        let leases = match u64::try_from(leases) {
            Ok(value) if value != u64::MAX => value,
            _ => u64::MAX,
        };
        add(&self.claims, leases);
    }

    pub(crate) fn claim_timed(&self, waiting: Instant, claiming: Instant, empty: bool) {
        add(&self.claim_calls, 1);
        add(&self.claim_empty, u64::from(empty));
        add(
            &self.claim_reserve_ns,
            bounded(claiming.saturating_duration_since(waiting).as_nanos()),
        );
        add(&self.claim_store_ns, bounded(claiming.elapsed().as_nanos()));
    }

    pub(crate) fn skipped_children(&self, count: u64) {
        add(&self.child_requests_skipped, count);
    }

    fn snapshot(&self, metrics: &mut SweepMetrics) {
        let state = MetricsState {
            decode_ns: self.decode_ns.load(Ordering::Relaxed),
            store_commit_ns: self.store_commit_ns.load(Ordering::Relaxed),
            store_commits: self.store_commits.load(Ordering::Relaxed),
            claims: self.claims.load(Ordering::Relaxed),
            claim_calls: self.claim_calls.load(Ordering::Relaxed),
            claim_empty: self.claim_empty.load(Ordering::Relaxed),
            claim_reserve_ns: self.claim_reserve_ns.load(Ordering::Relaxed),
            claim_store_ns: self.claim_store_ns.load(Ordering::Relaxed),
            child_requests_skipped: self.child_requests_skipped.load(Ordering::Relaxed),
        };
        state.publish(metrics);
        metrics.phase_timing = phase_snapshot(&self.phases);
        metrics.slowest_scopes = slowest_scopes(&self.scope_calls);
        metrics.phase_histograms = phase_histograms(&self.scope_calls);
    }
}

fn phase_snapshot(phases: &OnceLock<PhaseInstants>) -> Option<SweepPhaseTiming> {
    let phases = phases.get()?;
    Some(SweepPhaseTiming {
        catalog_loaded_ms: phases.catalog_loaded_ms,
        first_aws_request_ms: phase_value(&phases.first_aws_request_ms),
        last_aws_response_ms: phase_value(&phases.last_aws_response_ms),
        final_commit_ms: phase_value(&phases.final_commit_ms),
        exit_ms: match phase_value(&phases.exit_ms) {
            Some(value) => value,
            None => phase_elapsed_ms(phases.started),
        },
    })
}

fn phase_value(value: &AtomicU64) -> Option<u64> {
    let value = value.load(Ordering::Relaxed);
    (value != PHASE_NOT_RECORDED).then_some(value)
}

/// `fetch_max` would never move a slot off its `u64::MAX` "not recorded" sentinel.
fn record_latest(slot: &AtomicU64, value: u64) {
    let mut current = slot.load(Ordering::Relaxed);
    while current == PHASE_NOT_RECORDED || current < value {
        match slot.compare_exchange_weak(current, value, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return,
            Err(seen) => current = seen,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn phase_bucket(nanoseconds: u64) -> usize {
    let bucket = if nanoseconds <= 1 {
        0
    } else {
        usize::try_from(
            u64::BITS
                .saturating_sub(nanoseconds.leading_zeros())
                .saturating_sub(1),
        )
        .unwrap_or(usize::MAX)
    };
    bucket.min(63)
}

fn phase_index(phase: PhaseKind) -> usize {
    match phase {
        PhaseKind::Queue => 0,
        PhaseKind::InternalAdmission => 1,
        PhaseKind::AttemptSuccess => 2,
        PhaseKind::AttemptFailure => 3,
        PhaseKind::RetrySleep => 4,
        PhaseKind::StoreCommitSuccess => 5,
        PhaseKind::StoreCommitFailure => 6,
    }
}

fn phase_shard(service: &str, operation: &str, region: &str) -> usize {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    service.hash(&mut hasher);
    operation.hash(&mut hasher);
    region.hash(&mut hasher);
    usize::try_from(hasher.finish() % 16).unwrap_or(0)
}

fn phase_name(phase: PhaseKind) -> &'static str {
    match phase {
        PhaseKind::Queue => "queue",
        PhaseKind::InternalAdmission => "limiter_admission",
        PhaseKind::AttemptSuccess => "attempt_success",
        PhaseKind::AttemptFailure => "attempt_failure",
        PhaseKind::RetrySleep => "retry_sleep",
        PhaseKind::StoreCommitSuccess => "store_commit_success",
        PhaseKind::StoreCommitFailure => "store_commit_failure",
    }
}

fn bucket_value(bucket: usize) -> u64 {
    if bucket >= 63 {
        u64::MAX
    } else {
        1_u64
            .checked_shl(u32::try_from(bucket.saturating_add(1)).unwrap_or(63))
            .unwrap_or(u64::MAX)
            .saturating_sub(1)
    }
}

fn percentile(totals: &PhaseTotals, numerator: u64, denominator: u64) -> u64 {
    let rank = totals
        .samples
        .saturating_mul(numerator)
        .div_ceil(denominator)
        .max(1);
    let mut seen = 0_u64;
    for (bucket, count) in totals.buckets.iter().enumerate() {
        seen = seen.saturating_add(*count);
        if seen >= rank {
            return bucket_value(bucket);
        }
    }
    totals.max_ns
}

fn phase_histograms(calls: &ScopeCalls) -> Vec<PhaseHistogramMetric> {
    let mut output = Vec::new();
    for shard in calls {
        let entries = lock(shard);
        for (key, totals) in entries.iter() {
            for phase in [
                PhaseKind::Queue,
                PhaseKind::InternalAdmission,
                PhaseKind::AttemptSuccess,
                PhaseKind::AttemptFailure,
                PhaseKind::RetrySleep,
                PhaseKind::StoreCommitSuccess,
                PhaseKind::StoreCommitFailure,
            ] {
                let Some(totals) = totals.phases.get(phase_index(phase)) else {
                    continue;
                };
                if totals.samples == 0 {
                    continue;
                }
                output.push(PhaseHistogramMetric {
                    service: key.0.clone(),
                    operation: key.1.clone(),
                    region: key.2.clone(),
                    phase: phase_name(phase).to_owned(),
                    samples: totals.samples,
                    p50_ns: percentile(totals, 50, 100),
                    p99_ns: percentile(totals, 99, 100),
                    max_ns: totals.max_ns,
                });
            }
        }
    }
    output.sort_by(|left, right| {
        (&left.service, &left.operation, &left.region).cmp(&(
            &right.service,
            &right.operation,
            &right.region,
        ))
    });
    output
}

fn phase_elapsed_ms(started: Instant) -> u64 {
    bounded(started.elapsed().as_millis())
}

fn slowest_scopes(scope_calls: &ScopeCalls) -> Vec<SlowScopeMetric> {
    let mut heap: BinaryHeap<Reverse<HeapScope>> = BinaryHeap::with_capacity(SLOW_SCOPE_LIMIT);
    for shard in scope_calls {
        let calls = lock(shard);
        calls.iter().for_each(|(key, totals)| {
            let replace = heap.len() < SLOW_SCOPE_LIMIT
                || match heap.peek() {
                    None => true,
                    Some(Reverse(slowest)) => {
                        (totals.wall_ns, key) > (slowest.wall_ns, &slowest.key)
                    }
                };
            if replace {
                let candidate = HeapScope {
                    wall_ns: totals.wall_ns,
                    key: key.clone(),
                    pages: totals.pages,
                    retries: totals.retries,
                };
                if heap.len() == SLOW_SCOPE_LIMIT {
                    if heap.pop().is_some() {
                        heap.push(Reverse(candidate));
                    }
                } else {
                    heap.push(Reverse(candidate));
                }
            }
        });
    }
    heap.into_sorted_vec()
        .into_iter()
        .map(|Reverse(scope)| SlowScopeMetric {
            service: scope.key.0,
            operation: scope.key.1,
            region: scope.key.2,
            wall_ns: scope.wall_ns,
            pages: scope.pages,
            retries: scope.retries,
        })
        .collect()
}

pub(crate) fn endpoint_phase_delta(
    current: &[inventory_sdk_runtime::EndpointPhaseHistogram],
    baseline: &[inventory_sdk_runtime::EndpointPhaseHistogram],
) -> Vec<inventory_sdk_runtime::EndpointPhaseHistogram> {
    let mut phases = Vec::with_capacity(current.len());
    current.iter().for_each(|phase| {
        let previous = baseline.iter().find(|old| {
            old.service == phase.service && old.region == phase.region && old.phase == phase.phase
        });
        let buckets = std::array::from_fn(|index| {
            phase
                .buckets
                .get(index)
                .copied()
                .unwrap_or(0)
                .saturating_sub(
                    previous
                        .and_then(|old| old.buckets.get(index))
                        .copied()
                        .unwrap_or(0),
                )
        });
        let samples = buckets
            .iter()
            .fold(0_u64, |sum, count| sum.saturating_add(*count));
        if samples == 0 {
            return;
        }
        phases.push(inventory_sdk_runtime::EndpointPhaseHistogram {
            service: phase.service.clone(),
            region: phase.region.clone(),
            phase: phase.phase.clone(),
            samples,
            p50_ns: bucket_percentile(&buckets, samples, 50, 100),
            p99_ns: bucket_percentile(&buckets, samples, 99, 100),
            max_ns: buckets
                .iter()
                .rposition(|count| *count != 0)
                .map_or(0, bucket_value),
            buckets,
        });
    });
    phases.sort_unstable_by(|left, right| {
        left.service
            .cmp(&right.service)
            .then_with(|| left.region.cmp(&right.region))
            .then_with(|| left.phase.cmp(&right.phase))
    });
    phases
}

fn bucket_percentile(buckets: &[u64; 64], samples: u64, numerator: u64, denominator: u64) -> u64 {
    let rank = samples
        .saturating_mul(numerator)
        .saturating_add(denominator.saturating_sub(1))
        .checked_div(denominator)
        .unwrap_or(u64::MAX)
        .max(1);
    let mut seen = 0_u64;
    buckets
        .iter()
        .enumerate()
        .find_map(|(bucket, count)| {
            seen = seen.saturating_add(*count);
            (seen >= rank).then(|| bucket_value(bucket))
        })
        .unwrap_or(u64::MAX)
}

pub(crate) fn complete(
    metrics: &mut SweepMetrics,
    counters: &Accumulators,
    executor: inventory_engine::limiter::ExecutorStats,
    transport: Option<inventory_sdk_runtime::Statistics>,
) {
    counters.snapshot(metrics);
    metrics.api_attempts = executor.attempts;
    metrics.api_retries = executor.retries;
    metrics.api_throttles = executor.throttles;
    if let Some(transport) = transport {
        metrics.requests_sent = Some(transport.requests_sent);
        metrics.bytes_read = Some(transport.bytes_read);
        metrics.request_errors = Some(transport.request_errors);
        metrics.network_timeouts = Some(transport.timeouts);
        metrics.dns_deadlines = Some(transport.dns_deadlines);
        metrics.tcp_deadlines = Some(transport.tcp_deadlines);
        metrics.tls_deadlines = Some(transport.tls_deadlines);
        metrics.connection_admission_wait_ns = Some(transport.connection_admission_wait_ns);
        metrics.handshake_p99_ns = Some(transport.handshake_p99_ns);
        metrics.dns_p99_ns = Some(transport.dns_p99_ns);
        metrics.dns_max_ns = Some(transport.dns_max_ns);
        metrics.tcp_p99_ns = Some(transport.tcp_p99_ns);
        metrics.tcp_max_ns = Some(transport.tcp_max_ns);
        metrics.tls_p99_ns = Some(transport.tls_p99_ns);
        metrics.tls_max_ns = Some(transport.tls_max_ns);
        metrics.connections_opened = Some(transport.connections_opened);
        metrics.connections_closed = Some(transport.connections_closed);
        metrics.capacity_evictions = Some(transport.capacity_evictions);
        metrics.idle_gaps = Some(transport.idle_gaps);
        metrics.idle_gaps_over_timeout = Some(transport.idle_gaps_over_timeout);
        metrics.idle_gap_reconnects = Some(transport.idle_gap_reconnects);
        metrics.idle_gap_reconnect_rate_ppm = Some(transport.idle_gap_reconnect_rate_ppm);
        metrics.requests_reused = Some(transport.requests_reused);
        metrics.http2_requests = Some(transport.http2_requests);
        metrics.handshake_ns = Some(transport.handshake_ns);
        metrics.dns_ns = Some(transport.dns_ns);
        metrics.tcp_ns = Some(transport.tcp_ns);
        metrics.tls_ns = Some(transport.tls_ns);
        metrics.hosts = Some(transport.hosts);
        metrics.endpoint_phase_histograms = transport.endpoint_phase_histograms;
    }
    if let Some((user, system, rss)) = process::snapshot() {
        metrics.cpu_user_ms = user;
        metrics.cpu_system_ms = system;
        metrics.peak_rss_kb = rss;
        metrics.process_metrics_available = true;
    }
}

pub(crate) fn elapsed_ms(started: Instant) -> u64 {
    bounded(started.elapsed().as_millis())
}
pub(crate) fn elapsed_ns(started: Instant) -> u64 {
    bounded(started.elapsed().as_nanos())
}

pub(crate) fn duration_ns(duration: std::time::Duration) -> u64 {
    bounded(duration.as_nanos())
}

fn bounded(value: u128) -> u64 {
    let Ok(value) = u64::try_from(value) else {
        return u64::MAX;
    };
    value
}

fn add(counter: &AtomicU64, amount: u64) {
    counter.update(Ordering::Relaxed, Ordering::Relaxed, |value| {
        value.saturating_add(amount)
    });
}

#[cfg(test)]
mod scope_timing_tests {
    use super::{slowest_scopes, Accumulators};

    #[test]
    fn scope_timings_aggregate_calls_and_keep_only_the_slowest_ten() {
        let metrics = Accumulators::default();
        (0_u64..12).for_each(|index| {
            metrics.record_scope_call(
                "ec2",
                &format!("operation-{index}"),
                "us-east-1",
                index.saturating_mul(100),
                1,
                index,
            );
        });
        metrics.record_scope_call("ec2", "operation-11", "us-east-1", 50, 1, 1);
        let slowest = slowest_scopes(&metrics.scope_calls);
        assert_eq!(slowest.len(), 10);
        assert_eq!(
            slowest.first().map(|scope| scope.operation.as_str()),
            Some("operation-11")
        );
        assert_eq!(
            slowest.last().map(|scope| scope.operation.as_str()),
            Some("operation-2")
        );
        assert_eq!(slowest.first().map(|scope| scope.wall_ns), Some(1_150));
        assert_eq!(slowest.first().map(|scope| scope.pages), Some(2));
        assert_eq!(slowest.first().map(|scope| scope.retries), Some(12));
    }
}
