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
        request_errors: 1,
    };
    let mut metrics = SweepMetrics::default();
    complete(
        &mut metrics,
        &Accumulators::default(),
        executor,
        Some(transport),
    );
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
            metrics.request_errors
        ),
        (Some(9), Some(123), Some(1))
    );
}
