use aws_smithy_runtime_api::client::http::telemetry::ConnectionUsage;
use http::Version;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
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

    #[cfg(test)]
    fn evicted_idle_connection(&self) {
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
    ) {
        saturating_add(&self.0.handshake_ns, handshake_ns);
        if let Some(phases) = phases {
            saturating_add(&self.0.dns_ns, phases.dns_ns);
            saturating_add(&self.0.tcp_ns, phases.tcp_ns);
            saturating_add(&self.0.tls_ns, phases.tls_ns);
            self.0.dns.record(Duration::from_nanos(phases.dns_ns));
            self.0.tcp.record(Duration::from_nanos(phases.tcp_ns));
            self.0.tls.record(Duration::from_nanos(phases.tls_ns));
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
            idle_gaps: totals.idle_gaps,
            idle_gap_p99_ns: totals.idle_gap_p99_ns,
            idle_gap_max_ns: totals.idle_gap_max_ns,
            idle_gaps_over_timeout: totals.idle_gaps_over_timeout,
            idle_gap_reconnects: totals.idle_gap_reconnects,
            idle_gap_reconnect_rate_ppm: if totals.idle_gaps_over_timeout == 0 {
                0
            } else {
                u64::try_from(
                    u128::from(totals.idle_gap_reconnects).saturating_mul(1_000_000)
                        / u128::from(totals.idle_gaps_over_timeout),
                )
                .map_or(u64::MAX, |rate| rate)
            },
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

const MAX_TRACKED_HOSTS: usize = 16_384;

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

    use super::{SharedStatistics, SocketTelemetry, Statistics};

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
    fn transport_statistics_preserve_connection_and_host_counts() -> TestResult {
        let statistics = SharedStatistics::default();
        statistics.record_connection("dynamodb.us-east-1.amazonaws.com", 17, None);
        statistics.record_connection("sts.us-east-1.amazonaws.com", 0, None);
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
                connection_admission_wait_ns: 5,
                requests_reused: 1,
                handshake_ns: 17,
                http2_requests: 2,
                hosts: 3,
                ..Statistics::default()
            },
            "transport statistics",
        )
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
