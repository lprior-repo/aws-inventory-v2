use aws_smithy_runtime_api::client::http::telemetry::ConnectionUsage;
use http::Version;
use serde::{Serialize, Serializer};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::Duration;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct TransportMetricScope {
    pub service: Arc<str>,
    pub region: Arc<str>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct EndpointPhaseHistogram {
    pub service: Box<str>,
    pub region: Box<str>,
    pub phase: String,
    pub samples: u64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
    #[serde(serialize_with = "serialize_phase_buckets")]
    pub buckets: [u64; 64],
}

impl Default for EndpointPhaseHistogram {
    fn default() -> Self {
        Self {
            service: Box::default(),
            region: Box::default(),
            phase: String::default(),
            samples: 0,
            p50_ns: 0,
            p99_ns: 0,
            max_ns: 0,
            buckets: [0; 64],
        }
    }
}

fn serialize_phase_buckets<S>(buckets: &[u64; 64], serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    buckets.as_slice().serialize(serializer)
}

#[derive(Default)]
struct EndpointPhaseTotals {
    dns: crate::latency::Histogram,
    tcp: crate::latency::Histogram,
    tls: crate::latency::Histogram,
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Statistics {
    pub requests_sent: u64,
    pub bytes_read: u64,
    pub bytes_written: u64,
    pub request_errors: u64,
    pub connections_opened: u64,
    pub connections_closed: u64,
    pub requests_reused: u64,
    /// Sum of the TLS phase only (not DNS or TCP).
    pub handshake_ns: u64,
    pub handshake_p99_ns: u64,
    pub handshake_max_ns: u64,
    pub dns_ns: u64,
    pub dns_p99_ns: u64,
    pub dns_max_ns: u64,
    pub tcp_ns: u64,
    pub tcp_p99_ns: u64,
    pub tcp_max_ns: u64,
    pub tls_ns: u64,
    pub tls_p99_ns: u64,
    pub tls_max_ns: u64,
    pub endpoint_phase_histograms: Vec<EndpointPhaseHistogram>,
    /// Actual evictions performed to free capped transport capacity.
    pub capacity_evictions: u64,
    pub idle_pool_evictions: u64,
    pub connection_admission_wait_ns: u64,
    pub idle_gaps: u64,
    pub idle_gap_p99_ns: u64,
    pub idle_gap_max_ns: u64,
    /// Observed intervals at or beyond configured pool idle timeout; not proof of eviction.
    pub idle_gaps_over_timeout: u64,
    /// New TCP sockets following an observed idle interval beyond pool timeout.
    pub idle_gap_reconnects: u64,
    pub idle_gap_reconnect_rate_ppm: u64,
    pub timeouts: u64,
    pub dns_deadlines: u64,
    pub tcp_deadlines: u64,
    pub tls_deadlines: u64,
    pub http2_requests: u64,
    pub hosts: u64,
}

#[derive(Default)]
struct SocketSnapshot {
    opened: u64,
    closed: u64,
    bytes_read: u64,
    bytes_written: u64,
    timeouts: u64,
    dns_deadlines: u64,
    tcp_deadlines: u64,
    tls_deadlines: u64,
    evictions: u64,
    admission_wait_ns: u64,
    handshake_p99_ns: u64,
    handshake_max_ns: u64,
    idle_gaps: u64,
    idle_gap_p99_ns: u64,
    idle_gap_max_ns: u64,
    idle_gaps_over_timeout: u64,
    idle_gap_reconnects: u64,
}

#[derive(Default)]
struct ScopedEndpointPhases(HashMap<(Arc<str>, Arc<str>), EndpointPhaseTotals>);

impl ScopedEndpointPhases {
    /// Record one phase sample for a scope pair, interning the pair only while
    /// the registry stays within its bound.
    fn record_scoped(
        &mut self,
        key: (Arc<str>, Arc<str>),
        phases: &crate::transport::deadline::PhaseSample,
    ) {
        if !self.0.contains_key(&key) && self.0.len() >= MAX_ENDPOINT_PHASES {
            return;
        }
        let totals = self.0.entry(key).or_default();
        totals.dns.record(Duration::from_nanos(phases.dns_ns));
        totals.tcp.record(Duration::from_nanos(phases.tcp_ns));
        totals.tls.record(Duration::from_nanos(phases.tls_ns));
    }
}

#[derive(Clone, Default)]
pub(crate) struct SharedStatistics(Arc<Inner>);

#[derive(Default)]
struct Inner {
    requests_sent: AtomicU64,
    request_errors: AtomicU64,
    requests_reused: AtomicU64,
    handshake_ns: AtomicU64,
    dns_ns: AtomicU64,
    tcp_ns: AtomicU64,
    tls_ns: AtomicU64,
    dns: crate::latency::Histogram,
    tcp: crate::latency::Histogram,
    tls: crate::latency::Histogram,
    endpoint_phases: Mutex<ScopedEndpointPhases>,
    metric_scopes: Mutex<Vec<Arc<TransportMetricScope>>>,
    http2_requests: AtomicU64,
    primary_socket: OnceLock<Arc<SocketTelemetry>>,
    socket_telemetry: Mutex<HashMap<usize, Arc<SocketTelemetry>>>,
    hosts: RwLock<HashSet<Box<str>>>,
    latency: crate::latency::ApiLatencyMetrics,
}

#[derive(Debug, Default)]
pub(crate) struct SocketTelemetry {
    opened: AtomicU64,
    closed: AtomicU64,
    bytes_read: AtomicU64,
    bytes_written: AtomicU64,
    timeouts: AtomicU64,
    dns_deadlines: AtomicU64,
    tcp_deadlines: AtomicU64,
    tls_deadlines: AtomicU64,
    idle_pool_evictions: AtomicU64,
    connection_admission_wait_ns: AtomicU64,
    handshake: crate::latency::Histogram,
    origin_idle_gap: crate::latency::Histogram,
    idle_gaps_over_timeout: AtomicU64,
    idle_gap_reconnects: AtomicU64,
}

impl SocketTelemetry {
    pub(crate) fn opened(&self) {
        saturating_add(&self.opened, 1);
    }

    pub(crate) fn closed(&self) {
        saturating_add(&self.closed, 1);
    }

    pub(crate) fn bytes_read(&self, bytes: u64) {
        saturating_add(&self.bytes_read, bytes);
    }
    pub(crate) fn bytes_written(&self, bytes: u64) {
        saturating_add(&self.bytes_written, bytes);
    }

    pub(crate) fn timeout(&self) {
        saturating_add(&self.timeouts, 1);
    }

    pub(crate) fn dns_deadline(&self) {
        saturating_add(&self.dns_deadlines, 1);
    }

    pub(crate) fn tcp_deadline(&self) {
        saturating_add(&self.tcp_deadlines, 1);
    }

    pub(crate) fn tls_deadline(&self) {
        saturating_add(&self.tls_deadlines, 1);
    }

    pub(crate) fn evicted_idle_connection(&self) {
        saturating_add(&self.idle_pool_evictions, 1);
    }

    pub(crate) fn record_admission_wait(&self, wait_ns: u64) {
        saturating_add(&self.connection_admission_wait_ns, wait_ns);
    }

    pub(crate) fn record_handshake(&self, elapsed: std::time::Duration) {
        self.handshake.record(elapsed);
    }

    pub(crate) fn record_origin_idle_gap(&self, elapsed: std::time::Duration) {
        self.origin_idle_gap.record(elapsed);
    }

    pub(crate) fn record_idle_timeout_gap(&self) {
        saturating_add(&self.idle_gaps_over_timeout, 1);
    }

    pub(crate) fn record_idle_gap_reconnect(&self) {
        saturating_add(&self.idle_gap_reconnects, 1);
    }

    #[cfg(test)]
    pub(crate) fn idle_gap_metrics(&self) -> (u64, u64, u64) {
        (
            self.origin_idle_gap.summary().samples,
            self.idle_gaps_over_timeout.load(Ordering::Relaxed),
            self.idle_gap_reconnects.load(Ordering::Relaxed),
        )
    }

    fn snapshot(&self) -> SocketSnapshot {
        let handshake = self.handshake.summary();
        let idle_gap = self.origin_idle_gap.summary();
        SocketSnapshot {
            opened: self.opened.load(Ordering::Relaxed),
            closed: self.closed.load(Ordering::Relaxed),
            bytes_read: self.bytes_read.load(Ordering::Relaxed),
            bytes_written: self.bytes_written.load(Ordering::Relaxed),
            timeouts: self.timeouts.load(Ordering::Relaxed),
            dns_deadlines: self.dns_deadlines.load(Ordering::Relaxed),
            tcp_deadlines: self.tcp_deadlines.load(Ordering::Relaxed),
            tls_deadlines: self.tls_deadlines.load(Ordering::Relaxed),
            evictions: self.idle_pool_evictions.load(Ordering::Relaxed),
            admission_wait_ns: self.connection_admission_wait_ns.load(Ordering::Relaxed),
            handshake_p99_ns: handshake.p99_ns,
            handshake_max_ns: handshake.max_ns,
            idle_gaps: idle_gap.samples,
            idle_gap_p99_ns: idle_gap.p99_ns,
            idle_gap_max_ns: idle_gap.max_ns,
            idle_gaps_over_timeout: self.idle_gaps_over_timeout.load(Ordering::Relaxed),
            idle_gap_reconnects: self.idle_gap_reconnects.load(Ordering::Relaxed),
        }
    }
}

impl SharedStatistics {
    pub(crate) fn metric_scope(&self, service: &str, region: &str) -> Arc<TransportMetricScope> {
        let mut scopes = match self.0.metric_scopes.lock() {
            Ok(scopes) => scopes,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(scope) = scopes
            .iter()
            .find(|scope| scope.service.as_ref() == service && scope.region.as_ref() == region)
        {
            return Arc::clone(scope);
        }
        let scope = Arc::new(TransportMetricScope {
            service: Arc::from(service),
            region: Arc::from(region),
        });
        if scopes.len() < MAX_METRIC_SCOPES {
            scopes.push(Arc::clone(&scope));
        }
        scope
    }
}

impl SharedStatistics {
    pub(crate) fn latency(&self) -> &crate::latency::ApiLatencyMetrics {
        &self.0.latency
    }

    pub(crate) fn request_sent(&self) {
        saturating_add(&self.0.requests_sent, 1);
    }

    pub(crate) fn request_error(&self) {
        saturating_add(&self.0.request_errors, 1);
    }

    pub(crate) fn record_connection(
        &self,
        host: &str,
        handshake_ns: u64,
        phases: Option<crate::transport::deadline::PhaseSample>,
        scope: Option<&TransportMetricScope>,
    ) {
        saturating_add(&self.0.handshake_ns, handshake_ns);
        if let Some(phases) = phases {
            saturating_add(&self.0.dns_ns, phases.dns_ns);
            saturating_add(&self.0.tcp_ns, phases.tcp_ns);
            saturating_add(&self.0.tls_ns, phases.tls_ns);
            self.0.dns.record(Duration::from_nanos(phases.dns_ns));
            self.0.tcp.record(Duration::from_nanos(phases.tcp_ns));
            self.0.tls.record(Duration::from_nanos(phases.tls_ns));
            if let Some(scope) = scope {
                let mut endpoint_phases = match self.0.endpoint_phases.lock() {
                    Ok(endpoint_phases) => endpoint_phases,
                    Err(poisoned) => poisoned.into_inner(),
                };
                endpoint_phases.record_scoped(
                    (Arc::clone(&scope.service), Arc::clone(&scope.region)),
                    &phases,
                );
            }
        }
        self.record_host(host);
    }

    pub(crate) fn track_socket_telemetry(&self, telemetry: &Arc<SocketTelemetry>) {
        // The usual case has one connector for the lifetime of this scope.
        // Keep that registration lock-free after first use. Retained Arcs
        // prevent address reuse in the additional-connectors table.
        let primary = self.0.primary_socket.get_or_init(|| Arc::clone(telemetry));
        if Arc::ptr_eq(primary, telemetry) {
            return;
        }
        let identity = Arc::as_ptr(telemetry).addr();
        let mut tracked = match self.0.socket_telemetry.lock() {
            Ok(tracked) => tracked,
            Err(poisoned) => poisoned.into_inner(),
        };
        tracked
            .entry(identity)
            .or_insert_with(|| Arc::clone(telemetry));
    }

    pub(crate) fn record_host(&self, host: &str) {
        let hosts = match self.0.hosts.read() {
            Ok(hosts) => hosts,
            Err(poisoned) => poisoned.into_inner(),
        };
        if hosts.len() >= MAX_TRACKED_HOSTS || hosts.contains(host) {
            return;
        }
        drop(hosts);
        let mut hosts = match self.0.hosts.write() {
            Ok(hosts) => hosts,
            Err(poisoned) => poisoned.into_inner(),
        };
        if hosts.len() < MAX_TRACKED_HOSTS && !hosts.contains(host) {
            hosts.insert(host.into());
        }
    }

    pub(crate) fn record_request(&self, usage: ConnectionUsage, http_version: Version) {
        if matches!(usage, ConnectionUsage::Reused) {
            saturating_add(&self.0.requests_reused, 1);
        }
        if http_version == Version::HTTP_2 {
            saturating_add(&self.0.http2_requests, 1);
        }
    }

    pub(crate) fn snapshot(&self) -> Statistics {
        let hosts = match self.0.hosts.read() {
            Ok(hosts) => hosts.len(),
            Err(poisoned) => poisoned.into_inner().len(),
        };
        let telemetry = match self.0.socket_telemetry.lock() {
            Ok(telemetry) => telemetry,
            Err(poisoned) => poisoned.into_inner(),
        };
        let totals = self
            .0
            .primary_socket
            .get()
            .into_iter()
            .chain(telemetry.values())
            .fold(SocketSnapshot::default(), |mut totals, socket| {
                let current = socket.snapshot();
                totals.opened = totals.opened.saturating_add(current.opened);
                totals.closed = totals.closed.saturating_add(current.closed);
                totals.bytes_read = totals.bytes_read.saturating_add(current.bytes_read);
                totals.bytes_written = totals.bytes_written.saturating_add(current.bytes_written);
                totals.timeouts = totals.timeouts.saturating_add(current.timeouts);
                totals.dns_deadlines = totals.dns_deadlines.saturating_add(current.dns_deadlines);
                totals.tcp_deadlines = totals.tcp_deadlines.saturating_add(current.tcp_deadlines);
                totals.tls_deadlines = totals.tls_deadlines.saturating_add(current.tls_deadlines);
                totals.evictions = totals.evictions.saturating_add(current.evictions);
                totals.admission_wait_ns = totals
                    .admission_wait_ns
                    .saturating_add(current.admission_wait_ns);
                totals.handshake_p99_ns = totals.handshake_p99_ns.max(current.handshake_p99_ns);
                totals.handshake_max_ns = totals.handshake_max_ns.max(current.handshake_max_ns);
                totals.idle_gaps = totals.idle_gaps.saturating_add(current.idle_gaps);
                totals.idle_gap_p99_ns = totals.idle_gap_p99_ns.max(current.idle_gap_p99_ns);
                totals.idle_gap_max_ns = totals.idle_gap_max_ns.max(current.idle_gap_max_ns);
                totals.idle_gaps_over_timeout = totals
                    .idle_gaps_over_timeout
                    .saturating_add(current.idle_gaps_over_timeout);
                totals.idle_gap_reconnects = totals
                    .idle_gap_reconnects
                    .saturating_add(current.idle_gap_reconnects);
                totals
            });
        let endpoint_phase_histograms = self.endpoint_phase_histograms();
        Statistics {
            requests_sent: self.0.requests_sent.load(Ordering::Relaxed),
            bytes_read: totals.bytes_read,
            bytes_written: totals.bytes_written,
            request_errors: self.0.request_errors.load(Ordering::Relaxed),
            connections_opened: totals.opened,
            connections_closed: totals.closed,
            requests_reused: self.0.requests_reused.load(Ordering::Relaxed),
            handshake_ns: self.0.handshake_ns.load(Ordering::Relaxed),
            handshake_p99_ns: totals.handshake_p99_ns,
            handshake_max_ns: totals.handshake_max_ns,
            dns_ns: self.0.dns_ns.load(Ordering::Relaxed),
            dns_p99_ns: self.0.dns.summary().p99_ns,
            dns_max_ns: self.0.dns.summary().max_ns,
            tcp_ns: self.0.tcp_ns.load(Ordering::Relaxed),
            tcp_p99_ns: self.0.tcp.summary().p99_ns,
            tcp_max_ns: self.0.tcp.summary().max_ns,
            tls_ns: self.0.tls_ns.load(Ordering::Relaxed),
            tls_p99_ns: self.0.tls.summary().p99_ns,
            tls_max_ns: self.0.tls.summary().max_ns,
            endpoint_phase_histograms,
            idle_gaps: totals.idle_gaps,
            idle_gap_p99_ns: totals.idle_gap_p99_ns,
            idle_gap_max_ns: totals.idle_gap_max_ns,
            idle_gaps_over_timeout: totals.idle_gaps_over_timeout,
            idle_gap_reconnects: totals.idle_gap_reconnects,
            idle_gap_reconnect_rate_ppm: rate_per_million(
                totals.idle_gap_reconnects,
                totals.idle_gaps_over_timeout,
            ),
            capacity_evictions: totals.evictions,
            timeouts: totals.timeouts,
            dns_deadlines: totals.dns_deadlines,
            tcp_deadlines: totals.tcp_deadlines,
            tls_deadlines: totals.tls_deadlines,
            idle_pool_evictions: totals.evictions,
            connection_admission_wait_ns: totals.admission_wait_ns,
            http2_requests: self.0.http2_requests.load(Ordering::Relaxed),
            hosts: u64::try_from(hosts).map_or(u64::MAX, |value| value.min(u64::from(u16::MAX))),
        }
    }
}

impl SharedStatistics {
    fn endpoint_phase_histograms(&self) -> Vec<EndpointPhaseHistogram> {
        let endpoint_phases = match self.0.endpoint_phases.lock() {
            Ok(endpoint_phases) => endpoint_phases,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut summaries = Vec::with_capacity(endpoint_phases.0.len().saturating_mul(3));
        endpoint_phases
            .0
            .iter()
            .for_each(|((service, region), totals)| {
                [
                    ("dns", &totals.dns),
                    ("tcp", &totals.tcp),
                    ("tls", &totals.tls),
                ]
                .into_iter()
                .for_each(|(phase, histogram)| {
                    let summary = histogram.summary();
                    if summary.samples != 0 {
                        summaries.push(EndpointPhaseHistogram {
                            service: service.to_string().into_boxed_str(),
                            region: region.to_string().into_boxed_str(),
                            phase: phase.to_owned(),
                            samples: summary.samples,
                            p50_ns: summary.p50_ns,
                            p99_ns: summary.p99_ns,
                            max_ns: summary.max_ns,
                            buckets: histogram.bucket_counts(),
                        });
                    }
                });
            });
        summaries.sort_unstable_by(|left, right| {
            left.service
                .cmp(&right.service)
                .then_with(|| left.region.cmp(&right.region))
                .then_with(|| left.phase.cmp(&right.phase))
        });
        summaries
    }
}

fn rate_per_million(count: u64, total: u64) -> u64 {
    if total == 0 {
        return 0;
    }
    let scaled = u128::from(count).saturating_mul(1_000_000);
    scaled
        .checked_div(u128::from(total))
        .and_then(|rate| u64::try_from(rate).ok())
        .unwrap_or(u64::MAX)
}

const MAX_TRACKED_HOSTS: usize = 16_384;

/// Bounds for the retained per-scope registries. Scopes and phase pairs past
/// their bound still record into the global histograms; only interning stops.
const MAX_METRIC_SCOPES: usize = 4_096;
const MAX_ENDPOINT_PHASES: usize = 16_384;

fn saturating_add(counter: &AtomicU64, amount: u64) {
    match counter.try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
        Some(current.saturating_add(amount))
    }) {
        Ok(_) | Err(_) => {}
    }
}

#[cfg(test)]
mod tests {

    use std::sync::Arc;

    use aws_smithy_runtime_api::client::http::telemetry::ConnectionUsage;
    use http::Version;

    use super::{EndpointPhaseHistogram, SharedStatistics, SocketTelemetry, Statistics};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn ensure_eq<T: std::fmt::Debug + PartialEq>(
        actual: T,
        expected: T,
        message: &str,
    ) -> TestResult {
        if actual == expected {
            Ok(())
        } else {
            Err(
                std::io::Error::other(format!("{message}: expected {expected:?}, got {actual:?}"))
                    .into(),
            )
        }
    }

    #[test]
    fn endpoint_phases_are_aggregated_only_for_the_bounded_service_region_scope() -> TestResult {
        let statistics = SharedStatistics::default();
        let first = statistics.metric_scope("s3", "us-east-1");
        let same = statistics.metric_scope("s3", "us-east-1");
        if !Arc::ptr_eq(&first, &same) {
            return Err(std::io::Error::other("equivalent scopes were not interned").into());
        }
        let other = statistics.metric_scope("ec2", "us-west-2");
        for (scope, dns_ns, tcp_ns, tls_ns) in
            [(&first, 2, 4, 8), (&first, 4, 8, 16), (&other, 32, 64, 128)]
        {
            statistics.record_connection(
                "service-host.example",
                tls_ns,
                Some(crate::transport::deadline::PhaseSample {
                    dns_ns,
                    tcp_ns,
                    tls_ns,
                }),
                Some(scope),
            );
        }
        let phases = statistics.snapshot().endpoint_phase_histograms;
        if phases.len() != 6 {
            return Err(
                std::io::Error::other("scoped phase histograms were merged or omitted").into(),
            );
        }
        for (service, region, phase, samples) in [
            ("ec2", "us-west-2", "dns", 1),
            ("ec2", "us-west-2", "tcp", 1),
            ("ec2", "us-west-2", "tls", 1),
            ("s3", "us-east-1", "dns", 2),
            ("s3", "us-east-1", "tcp", 2),
            ("s3", "us-east-1", "tls", 2),
        ] {
            if !phases.iter().any(|histogram| {
                histogram.service.as_ref() == service
                    && histogram.region.as_ref() == region
                    && histogram.phase == phase
                    && histogram.samples == samples
            }) {
                return Err(std::io::Error::other("expected scoped phase summary missing").into());
            }
        }
        Ok(())
    }

    #[test]
    fn transport_statistics_preserve_connection_and_host_counts() -> TestResult {
        let statistics = SharedStatistics::default();
        statistics.record_connection("dynamodb.us-east-1.amazonaws.com", 17, None, None);
        let scope = statistics.metric_scope("dynamodb", "us-east-1");
        statistics.record_connection(
            "dynamodb.us-east-1.amazonaws.com",
            0,
            Some(crate::transport::deadline::PhaseSample {
                dns_ns: 2,
                tcp_ns: 4,
                tls_ns: 8,
            }),
            Some(&scope),
        );
        statistics.record_connection("sts.us-east-1.amazonaws.com", 0, None, None);
        statistics.record_host("iam.us-east-1.amazonaws.com");
        statistics.record_host("iam.us-east-1.amazonaws.com");
        statistics.record_request(ConnectionUsage::Fresh, Version::HTTP_2);
        statistics.record_request(ConnectionUsage::Reused, Version::HTTP_2);
        let telemetry = Arc::new(SocketTelemetry::default());
        telemetry.opened();
        telemetry.opened();
        telemetry.closed();
        telemetry.bytes_read(11);
        telemetry.bytes_written(23);
        telemetry.timeout();
        telemetry.evicted_idle_connection();
        telemetry.record_admission_wait(5);
        statistics.track_socket_telemetry(&telemetry);
        ensure_eq(
            statistics.snapshot(),
            Statistics {
                bytes_read: 11,
                bytes_written: 23,
                connections_opened: 2,
                connections_closed: 1,
                timeouts: 1,
                idle_pool_evictions: 1,
                capacity_evictions: 1,
                connection_admission_wait_ns: 5,
                requests_reused: 1,
                handshake_ns: 17,
                dns_ns: 2,
                tcp_ns: 4,
                tls_ns: 8,
                dns_p99_ns: 3,
                dns_max_ns: 2,
                tcp_p99_ns: 7,
                tcp_max_ns: 4,
                tls_p99_ns: 15,
                tls_max_ns: 8,
                endpoint_phase_histograms: vec![
                    EndpointPhaseHistogram {
                        service: "dynamodb".into(),
                        region: "us-east-1".into(),
                        phase: "dns".into(),
                        samples: 1,
                        p50_ns: 3,
                        p99_ns: 3,
                        max_ns: 2,
                        buckets: {
                            let mut buckets = [0; 64];
                            buckets[1] = 1;
                            buckets
                        },
                    },
                    EndpointPhaseHistogram {
                        service: "dynamodb".into(),
                        region: "us-east-1".into(),
                        phase: "tcp".into(),
                        samples: 1,
                        p50_ns: 7,
                        p99_ns: 7,
                        max_ns: 4,
                        buckets: {
                            let mut buckets = [0; 64];
                            buckets[2] = 1;
                            buckets
                        },
                    },
                    EndpointPhaseHistogram {
                        service: "dynamodb".into(),
                        region: "us-east-1".into(),
                        phase: "tls".into(),
                        samples: 1,
                        p50_ns: 15,
                        p99_ns: 15,
                        max_ns: 8,
                        buckets: {
                            let mut buckets = [0; 64];
                            buckets[3] = 1;
                            buckets
                        },
                    },
                ],
                http2_requests: 2,
                hosts: 3,
                ..Statistics::default()
            },
            "transport statistics",
        )
    }

    #[test]
    fn scoped_registries_stay_within_their_bounds() -> TestResult {
        let statistics = SharedStatistics::default();
        // Exceed the larger of the two registry bounds so both the scope
        // registry and the endpoint-phase registry actually reach their caps.
        let total = super::MAX_ENDPOINT_PHASES.max(super::MAX_METRIC_SCOPES).saturating_add(16);
        for index in 0..total {
            let scope = statistics.metric_scope(&format!("service-{index}"), "us-east-1");
            statistics.record_connection(
                &format!("host-{index}.example"),
                1,
                Some(crate::transport::deadline::PhaseSample {
                    dns_ns: 1,
                    tcp_ns: 2,
                    tls_ns: 3,
                }),
                Some(&scope),
            );
        }
        let scopes = statistics
            .0
            .metric_scopes
            .lock()
            .map_err(|_| std::io::Error::other("metric scope registry poisoned"))?;
        ensure_eq(
            scopes.len(),
            super::MAX_METRIC_SCOPES,
            "the metric scope registry exceeded its bound",
        )?;
        drop(scopes);
        let phases = statistics
            .0
            .endpoint_phases
            .lock()
            .map_err(|_| std::io::Error::other("endpoint phase registry poisoned"))?;
        ensure_eq(
            phases.0.len(),
            super::MAX_ENDPOINT_PHASES,
            "the endpoint phase registry exceeded its bound",
        )?;
        drop(phases);
        let first = statistics.metric_scope("service-0", "us-east-1");
        let same = statistics.metric_scope("service-0", "us-east-1");
        if !Arc::ptr_eq(&first, &same) {
            return Err(
                std::io::Error::other("bounded interning lost an existing scope").into(),
            );
        }
        Ok(())
    }

    #[test]
    fn deadline_statistics_sum_shared_telemetries_once() -> TestResult {
        let statistics = SharedStatistics::default();
        let first = Arc::new(SocketTelemetry::default());
        first.dns_deadline();
        first.dns_deadline();
        first.tcp_deadline();
        for _ in 0..3 {
            first.timeout();
        }

        let second = Arc::new(SocketTelemetry::default());
        second.tcp_deadline();
        second.tls_deadline();
        second.tls_deadline();
        second.tls_deadline();
        for _ in 0..4 {
            second.timeout();
        }

        statistics.track_socket_telemetry(&first);
        statistics.track_socket_telemetry(&first);
        statistics.track_socket_telemetry(&second);

        ensure_eq(
            statistics.snapshot(),
            Statistics {
                timeouts: 7,
                dns_deadlines: 2,
                tcp_deadlines: 2,
                tls_deadlines: 3,
                ..Statistics::default()
            },
            "deadline statistics",
        )
    }
}
