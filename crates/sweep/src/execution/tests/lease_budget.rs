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

use super::support::{Fixture, TestResult, page};
use super::*;
use inventory_engine::inventory::StoreError;

#[test]
fn lease_budget_covers_one_page_call_and_its_attempts() -> TestResult {
    let settings = executor_config();
    let (attempt_time, backoff) = attempt_budget(settings)?;
    let expected = attempt_time
        .checked_add(backoff)
        .and_then(|value| value.checked_add(LEASE_MARGIN_MS))
        .ok_or("test lease budget overflow")?;
    assert_eq!(lease_budget(settings)?, i64::try_from(expected)?);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn lease_renewal_prevents_reclaim_and_rejects_a_finished_lease() -> TestResult {
    let fixture = Fixture::new("lease-heartbeat").await?;
    let claimed = fixture.seed().await?;
    fixture.store.release_lease(claimed).await?;
    let lease_ms = 1_000;
    let now = now_ms()?;
    let lease = fixture
        .store
        .claim(&fixture.sweep, now, lease_ms)
        .await?
        .ok_or("short lease absent")?;
    fixture.store.renew_lease(&lease, 5_000).await?;
    tokio::time::sleep(std::time::Duration::from_millis(1_100)).await;
    let expired_at = now_ms()?;
    assert!(
        fixture
            .store
            .claim(&fixture.sweep, expired_at, lease_ms)
            .await?
            .is_none()
    );
    fixture
        .store
        .commit_page(page(lease.clone(), expired_at, None))
        .await?;
    assert!(matches!(
        fixture.store.renew_lease(&lease, lease_ms).await,
        Err(StoreError::StaleLease)
    ));
    fixture.finish().await
}
