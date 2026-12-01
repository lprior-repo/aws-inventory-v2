use inventory_fleet::CredentialGate;
use std::{sync::Arc, time::Duration};
use tokio_util::sync::CancellationToken;

#[tokio::test(start_paused = true)]
async fn credentials_are_paced_without_serializing_network_time()
-> Result<(), Box<dyn std::error::Error>> {
    // Given: an explicit credential request rate and concurrent network work.
    // When: four credential loads enter the admission gate.
    // Then: starts are paced without serializing the work duration.
    let gate = Arc::new(CredentialGate::new(4, Some(2_000))?);
    let start = tokio::time::Instant::now();
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..4 {
        let gate = Arc::clone(&gate);
        tasks.spawn(async move {
            let cancel = CancellationToken::new();
            let permit = gate.enter(&cancel).await?;
            let at = tokio::time::Instant::now();
            tokio::time::sleep(Duration::from_secs(2)).await;
            drop(permit);
            Ok::<_, inventory_fleet::RunFailure>(at)
        });
    }
    let mut starts = Vec::new();
    while let Some(result) = tasks.join_next().await {
        starts.push(result??);
    }
    starts.sort_unstable();
    assert_eq!(
        starts.first().map(|value| value.duration_since(start)),
        Some(Duration::ZERO)
    );
    assert_eq!(
        starts.last().map(|value| value.duration_since(start)),
        Some(Duration::from_millis(1500))
    );
    assert_eq!(gate.statistics().admitted, 4);
    assert_eq!(gate.statistics().active, 0);
    assert_eq!(gate.statistics().peak, 4);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn credentials_without_rate_are_unpaced_but_respect_concurrency()
-> Result<(), Box<dyn std::error::Error>> {
    // Given: no credential-rate limit and two credential permits.
    // When: four credential loads contend while each holds its permit.
    // Then: the first pair starts together and the next pair waits only for capacity.
    let gate = Arc::new(CredentialGate::new(2, None)?);
    let start = tokio::time::Instant::now();
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..4 {
        let gate = Arc::clone(&gate);
        tasks.spawn(async move {
            let cancel = CancellationToken::new();
            let permit = gate.enter(&cancel).await?;
            let at = tokio::time::Instant::now();
            tokio::time::sleep(Duration::from_secs(1)).await;
            drop(permit);
            Ok::<_, inventory_fleet::RunFailure>(at)
        });
    }
    let mut starts = Vec::new();
    while let Some(result) = tasks.join_next().await {
        starts.push(result??);
    }
    starts.sort_unstable();
    assert_eq!(
        starts
            .iter()
            .take(2)
            .map(|at| at.duration_since(start))
            .collect::<Vec<_>>(),
        vec![Duration::ZERO; 2]
    );
    assert_eq!(
        starts.get(2).map(|at| at.duration_since(start)),
        Some(Duration::from_secs(1))
    );
    assert_eq!(gate.statistics().peak, 2);
    Ok(())
}

#[tokio::test]
async fn cancellation_does_not_consume_or_leak_credential_capacity()
-> Result<(), Box<dyn std::error::Error>> {
    // Given: one held permit, then a cancelled waiter.
    // When: capacity is released and another waiter enters.
    // Then: cancellation did not leak the bounded credential slot.
    let gate = CredentialGate::new(1, Some(1_000_000))?;
    let held_token = CancellationToken::new();
    let held = gate.enter(&held_token).await?;
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert!(gate.enter(&cancelled).await.is_err());
    drop(held);
    let next = gate.enter(&held_token).await?;
    drop(next);
    assert_eq!(gate.statistics().active, 0);
    assert_eq!(gate.statistics().peak, 1);
    Ok(())
}
