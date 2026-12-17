use super::fixture::{Fixture, PARTITION, TestResult, only, owned, reacquire};
use inventory_assessment::snapshot::s09::{ScopeExportError, read_scopes};
use std::time::Duration;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn pre_cancelled_read_after_success_rolls_back_and_can_retry() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture.sweep("s", PARTITION, 0, 0, 0).await?;
    let db = fixture.reader(1).await?;
    let keys = owned(&[b"a"]);
    let cancel = CancellationToken::new();
    let previous = read_scopes(db.snapshot().await?, "s", &keys, &cancel).await?;
    check_eq!(only(&previous.rows)?.observation, None);
    cancel.cancel();
    let rejected = read_scopes(db.snapshot().await?, "s", &keys, &cancel).await;
    check!(matches!(rejected, Err(ScopeExportError::Cancelled)));
    let rolled_back: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database()
         AND state='idle' AND query LIKE 'ROLLBACK%' AND xact_start IS NULL)",
    )
    .fetch_one(&fixture.pool)
    .await?;
    check!(rolled_back);
    fixture
        .outcome("s", b"a", "failed", 1, Some("retry"))
        .await?;
    let retry = read_scopes(db.snapshot().await?, "s", &keys, &CancellationToken::new()).await?;
    check_eq!(
        only(&retry.rows)?
            .observation
            .as_ref()
            .and_then(|o| o.detail.as_deref()),
        Some("retry")
    );
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn cancellation_while_outcomes_are_locked_discards_the_metadata_draft() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture.sweep("s", PARTITION, 0, 0, 0).await?;
    let db = fixture.reader(1).await?;
    let keys = owned(&[b"a"]);
    let cancel = CancellationToken::new();
    let mut blocker = fixture.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.scope_outcomes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await?;
    let snapshot = db.snapshot().await?;
    let interrupt = async {
        super::fixture::wait_for_outcome_read(&fixture.pool).await?;
        cancel.cancel();
        blocker.rollback().await?;
        Ok::<(), sqlx::Error>(())
    };
    let (result, release) = timeout(Duration::from_secs(10), async {
        tokio::join!(read_scopes(snapshot, "s", &keys, &cancel), interrupt)
    })
    .await?;
    release?;
    check!(matches!(result, Err(ScopeExportError::Cancelled)));
    reacquire(&db).await?;
    fixture.finish().await
}
