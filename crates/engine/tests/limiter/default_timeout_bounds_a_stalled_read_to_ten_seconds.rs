use super::*;

#[tokio::test(start_paused = true)]
pub(super) async fn given_default_timeout_when_read_stalls_then_call_times_out_at_ten_seconds()
-> TestResult {
    // Given a default executor and a read operation that never resolves.
    let executor = ApiExecutor::with_seed(
        ExecutorConfig {
            max_attempts: 1,
            ..ExecutorConfig::default()
        },
        42,
    )?;
    let started = Instant::now();

    // When the caller awaits that operation.
    let result = executor
        .execute("stalled-read", pending::<Result<(), ApiError>>)
        .await;

    // Then it times out at the configured ten-second boundary.
    assert!(matches!(result, Err(ApiError::Exhausted(message)) if message == "attempt timeout"));
    assert_eq!(
        Instant::now().duration_since(started),
        Duration::from_secs(10)
    );
    assert_eq!(executor.stats().timeouts, 1);
    Ok(())
}
