use inventory_fleet::CredentialGate;
use std::{sync::Arc, time::Duration};
use tokio_util::sync::CancellationToken;

#[tokio::test(start_paused = true)]
async fn credentials_are_paced_without_serializing_network_time()
-> Result<(), Box<dyn std::error::Error>> {
    let gate = Arc::new(CredentialGate::new(4, 2_000)?);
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

#[tokio::test]
async fn cancellation_does_not_consume_or_leak_credential_capacity()
-> Result<(), Box<dyn std::error::Error>> {
    let gate = CredentialGate::new(1, 1_000_000)?;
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
