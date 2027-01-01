use super::*;

#[derive(Debug, Eq, PartialEq)]
struct Trace {
    starts: Vec<Duration>,
    result: Result<usize, ApiError>,
    stats: ExecutorStats,
}

async fn replay(seed: u64) -> Result<Vec<Trace>, ApiError> {
    let config = ExecutorConfig {
        max_attempts: 3,
        ..ExecutorConfig::default()
    };
    let executor = ApiExecutor::with_seed(config, seed)?;
    let mut traces = Vec::new();
    for failures in [2_usize, 3, 0, 1] {
        let origin = Instant::now();
        let mut starts = Vec::new();
        let result = executor
            .execute("replay", || {
                let index = starts.len();
                assert!(index < 3);
                starts.push(origin.elapsed());
                async move {
                    sleep(Duration::from_millis(7)).await;
                    if index < failures {
                        Err(ApiError::Transient("unavailable".into()))
                    } else {
                        Ok(index)
                    }
                }
            })
            .await;
        assert_eq!(starts.len(), failures.saturating_add(1).min(3));
        assert!(
            starts.windows(2).all(
                |pair| matches!(pair, [a,b] if b.saturating_sub(*a) >= Duration::from_millis(7))
            )
        );
        if failures == 3 {
            assert!(matches!(
                result,
                Err(ApiError::RetryExhausted {
                    kind: RetryKind::Transient,
                    ..
                })
            ));
        } else {
            assert_eq!(result, Ok(failures));
        }
        traces.push(Trace {
            starts,
            result,
            stats: executor.stats(),
        });
    }
    let stats = executor.stats();
    assert_eq!((stats.attempts, stats.retries), (9, 5));
    assert_eq!(
        (stats.successes, stats.failures, stats.in_flight),
        (3, 1, 0)
    );
    Ok(traces)
}

#[tokio::test(start_paused = true)]
async fn transient_retry_schedule_replays_exactly() -> Result<(), ApiError> {
    let baseline = replay(41).await?;
    assert_eq!(baseline, replay(41).await?);
    assert_ne!(baseline, replay(42).await?);
    Ok(())
}
