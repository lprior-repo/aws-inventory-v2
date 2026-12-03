use aws_smithy_runtime_api::client::http::telemetry::ConnectionUsage;
use http::Version;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Statistics {
    pub requests_sent: u64,
    pub bytes_read: u64,
    pub bytes_written: u64,
    pub request_errors: u64,
    pub connections_opened: u64,
    pub connections_closed: u64,
    pub requests_reused: u64,
    pub handshake_ns: u64,
    pub handshake_p99_ns: u64,
    pub handshake_max_ns: u64,
    pub timeouts: u64,
    pub idle_pool_evictions: u64,
    pub connection_admission_wait_ns: u64,
    pub http2_requests: u64,
    pub hosts: u64,
}

#[derive(Default)]
struct TelemetryTotals {
    opened: u64,
    closed: u64,
    bytes_read: u64,
    bytes_written: u64,
    timeouts: u64,
    evictions: u64,
    admission_wait_ns: u64,
    handshake_p99_ns: u64,
    handshake_max_ns: u64,
}

#[derive(Clone, Default)]
pub(crate) struct SharedStatistics(Arc<Inner>);

#[derive(Default)]
struct Inner {
    requests_sent: AtomicU64,
    request_errors: AtomicU64,
    requests_reused: AtomicU64,
    handshake_ns: AtomicU64,
    http2_requests: AtomicU64,
    socket_telemetry: Mutex<Vec<Arc<SocketTelemetry>>>,
    hosts: Mutex<HashSet<Box<str>>>,
    latency: crate::latency::ApiLatencyMetrics,
}

#[derive(Debug, Default)]
pub(crate) struct SocketTelemetry {
    opened: AtomicU64,
    closed: AtomicU64,
    bytes_read: AtomicU64,
    bytes_written: AtomicU64,
    timeouts: AtomicU64,
    idle_pool_evictions: AtomicU64,
    connection_admission_wait_ns: AtomicU64,
    handshake: crate::latency::Histogram,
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

    pub(crate) fn evicted_idle_connection(&self) {
        saturating_add(&self.idle_pool_evictions, 1);
    }

    pub(crate) fn record_admission_wait(&self, wait_ns: u64) {
        saturating_add(&self.connection_admission_wait_ns, wait_ns);
    }

    pub(crate) fn record_handshake(&self, elapsed: std::time::Duration) {
        self.handshake.record(elapsed);
    }

    fn snapshot(&self) -> (u64, u64, u64, u64, u64, u64, u64, u64, u64) {
        let handshake = self.handshake.summary();
        (
            self.opened.load(Ordering::Relaxed),
            self.closed.load(Ordering::Relaxed),
            self.bytes_read.load(Ordering::Relaxed),
            self.bytes_written.load(Ordering::Relaxed),
            self.timeouts.load(Ordering::Relaxed),
            self.idle_pool_evictions.load(Ordering::Relaxed),
            self.connection_admission_wait_ns.load(Ordering::Relaxed),
            handshake.p99_ns,
            handshake.max_ns,
        )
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

    pub(crate) fn record_connection(&self, host: &str, handshake_ns: u64) {
        saturating_add(&self.0.handshake_ns, handshake_ns);
        self.record_host(host);
    }

    pub(crate) fn track_socket_telemetry(&self, telemetry: Arc<SocketTelemetry>) {
        let mut tracked = match self.0.socket_telemetry.lock() {
            Ok(tracked) => tracked,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !tracked
            .iter()
            .any(|existing| Arc::ptr_eq(existing, &telemetry))
        {
            tracked.push(telemetry);
        }
    }

    pub(crate) fn record_host(&self, host: &str) {
        let mut hosts = match self.0.hosts.lock() {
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
        let hosts = match self.0.hosts.lock() {
            Ok(hosts) => hosts.len(),
            Err(poisoned) => poisoned.into_inner().len(),
        };
        let telemetry = match self.0.socket_telemetry.lock() {
            Ok(telemetry) => telemetry,
            Err(poisoned) => poisoned.into_inner(),
        };
        let totals = telemetry
            .iter()
            .fold(TelemetryTotals::default(), |mut totals, socket| {
                let current = socket.snapshot();
                totals.opened = totals.opened.saturating_add(current.0);
                totals.closed = totals.closed.saturating_add(current.1);
                totals.bytes_read = totals.bytes_read.saturating_add(current.2);
                totals.bytes_written = totals.bytes_written.saturating_add(current.3);
                totals.timeouts = totals.timeouts.saturating_add(current.4);
                totals.evictions = totals.evictions.saturating_add(current.5);
                totals.admission_wait_ns = totals.admission_wait_ns.saturating_add(current.6);
                totals.handshake_p99_ns = totals.handshake_p99_ns.max(current.7);
                totals.handshake_max_ns = totals.handshake_max_ns.max(current.8);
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
            timeouts: totals.timeouts,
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
        statistics.record_connection("dynamodb.us-east-1.amazonaws.com", 17);
        statistics.record_connection("sts.us-east-1.amazonaws.com", 0);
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
        statistics.track_socket_telemetry(telemetry);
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
}
