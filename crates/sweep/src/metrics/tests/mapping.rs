use super::*;

#[test]
fn given_sdk_statistics_when_snapshotted_then_supported_counts_are_reported() {
    let executor = inventory_engine::limiter::ExecutorStats {
        attempts: 29,
        retries: 3,
        throttles: 2,
        ..Default::default()
    };
    let transport = inventory_sdk_runtime::Statistics {
        requests_sent: 29,
        bytes_read: 123,
        bytes_written: 456,
        request_errors: 14,
        connections_opened: 15,
        connections_closed: 2,
        capacity_evictions: 1,
        idle_gaps: 2,
        idle_gap_p99_ns: 3,
        idle_gap_max_ns: 4,
        idle_gaps_over_timeout: 1,
        idle_gap_reconnects: 1,
        idle_gap_reconnect_rate_ppm: 1_000_000,
        requests_reused: 5,
        http2_requests: 6,
        dns_ns: 17,
        tcp_ns: 19,
        tls_ns: 23,
        handshake_ns: 7,
        handshake_p99_ns: 3,
        handshake_max_ns: 7,
        timeouts: 13,
        dns_deadlines: 3,
        tcp_deadlines: 4,
        tls_deadlines: 5,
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
    assert_eq!(metrics.network_timeouts, Some(13));
    assert_eq!(metrics.dns_deadlines, Some(3));
    assert_eq!(metrics.tcp_deadlines, Some(4));
    assert_eq!(metrics.tls_deadlines, Some(5));
    assert_eq!(metrics.connection_admission_wait_ns, Some(5));
    assert_eq!(metrics.connections_closed, Some(2));
    assert_eq!(metrics.capacity_evictions, Some(1));
    assert_eq!(metrics.idle_gaps, Some(2));
    assert_eq!(metrics.idle_gaps_over_timeout, Some(1));
    assert_eq!(metrics.idle_gap_reconnects, Some(1));
    assert_eq!(metrics.idle_gap_reconnect_rate_ppm, Some(1_000_000));
    assert_eq!(metrics.handshake_p99_ns, Some(3));
    assert_eq!(
        (
            metrics.api_attempts,
            metrics.api_retries,
            metrics.api_throttles
        ),
        (29, 3, 2)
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
            Some(29),
            Some(123),
            Some(14),
            Some(15),
            Some(5),
            Some(6),
            Some(7),
            Some(8)
        )
    );
}
