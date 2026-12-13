use super::*;

#[test]
fn given_sdk_statistics_when_snapshotted_then_supported_counts_are_reported() {
    let executor = inventory_engine::limiter::ExecutorStats {
        attempts: 9,
        retries: 3,
        throttles: 2,
        ..Default::default()
    };
    let transport = inventory_sdk_runtime::Statistics {
        requests_sent: 9,
        bytes_read: 123,
        bytes_written: 456,
        request_errors: 1,
        connections_opened: 4,
        connections_closed: 2,
        requests_reused: 5,
        http2_requests: 6,
        handshake_ns: 7,
        handshake_p99_ns: 3,
        handshake_max_ns: 7,
        timeouts: 2,
        idle_pool_evictions: 1,
        connection_admission_wait_ns: 5,
        hosts: 8,
    };
    let mut metrics = SweepMetrics::default();
    complete(
        &mut metrics,
        &Accumulators::default(),
        executor,
        Some(transport),
    );
    assert_eq!(metrics.network_timeouts, Some(2));
    assert_eq!(metrics.connection_admission_wait_ns, Some(5));
    assert_eq!(metrics.handshake_p99_ns, Some(3));
    assert_eq!(
        (
            metrics.api_attempts,
            metrics.api_retries,
            metrics.api_throttles
        ),
        (9, 3, 2)
    );
    assert_eq!(
        (
            metrics.requests_sent,
            metrics.bytes_read,
            metrics.request_errors,
            metrics.connections_opened,
            metrics.requests_reused,
            metrics.http2_requests,
            metrics.handshake_ns,
            metrics.hosts
        ),
        (
            Some(9),
            Some(123),
            Some(1),
            Some(4),
            Some(5),
            Some(6),
            Some(7),
            Some(8)
        )
    );
}
