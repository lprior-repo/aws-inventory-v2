#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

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
        dns_p99_ns: 18,
        dns_max_ns: 19,
        tcp_ns: 19,
        tcp_p99_ns: 20,
        tcp_max_ns: 21,
        tls_ns: 23,
        tls_p99_ns: 24,
        tls_max_ns: 25,
        endpoint_phase_histograms: vec![
            inventory_sdk_runtime::EndpointPhaseHistogram {
                service: "ec2".into(),
                region: "us-east-1".into(),
                phase: "dns".into(),
                samples: 3,
                p50_ns: 4,
                p99_ns: 7,
                max_ns: 8,
                buckets: {
                    let mut counts = [0; 64];
                    counts[2] = 3;
                    counts
                },
            },
            inventory_sdk_runtime::EndpointPhaseHistogram {
                service: "ec2".into(),
                region: "us-east-1".into(),
                phase: "tcp".into(),
                samples: 2,
                p50_ns: 8,
                p99_ns: 15,
                max_ns: 16,
                buckets: {
                    let mut counts = [0; 64];
                    counts[3] = 2;
                    counts
                },
            },
            inventory_sdk_runtime::EndpointPhaseHistogram {
                service: "ec2".into(),
                region: "us-east-1".into(),
                phase: "tls".into(),
                samples: 1,
                p50_ns: 16,
                p99_ns: 31,
                max_ns: 32,
                buckets: {
                    let mut counts = [0; 64];
                    counts[4] = 1;
                    counts
                },
            },
        ],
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
    assert_eq!(metrics.dns_ns, Some(17));
    assert_eq!(metrics.tcp_ns, Some(19));
    assert_eq!(metrics.tls_ns, Some(23));
    assert_eq!(metrics.endpoint_phase_histograms.len(), 3);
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
