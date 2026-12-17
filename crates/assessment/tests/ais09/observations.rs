use super::fixture::{Fixture, PARTITION, TestResult, owned, reacquire, text};
use inventory_assessment::snapshot::s09::{ScopeExportError, read_scopes};
use inventory_core::inventory::ScopeOutcome;
use inventory_read::StoreError;
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn duplicate_binary_keys_and_all_outcomes_keep_request_order_across_chunks() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture.sweep("s", PARTITION, 0, 0, 0).await?;
    let states = [
        ScopeOutcome::Complete,
        ScopeOutcome::Partial,
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ];
    for (index, state) in states.iter().enumerate() {
        fixture
            .outcome(
                "s",
                &[0xff, 0, u8::try_from(index)?],
                text(*state),
                i64::try_from(index)?,
                Some(text(*state)),
            )
            .await?;
    }
    let db = fixture.reader(1).await?;
    let keys: Vec<_> = (0..131_u8).rev().map(|i| vec![0xff, 0, i % 7]).collect();
    let result = read_scopes(db.snapshot().await?, "s", &keys, &CancellationToken::new()).await?;
    check_eq!(result.rows.len(), keys.len());
    for (row, key) in result.rows.iter().zip(&keys) {
        check_eq!(row.key, key.as_slice());
        let index = *key.last().ok_or("missing index")?;
        match states.get(usize::from(index)) {
            None => check!(row.observation.is_none()),
            Some(state) => {
                let value = row.observation.as_ref().ok_or("outcome dropped")?;
                check_eq!(value.outcome, *state);
                check_eq!(value.observed_at, i64::from(index));
                check_eq!(value.detail.as_deref(), Some(text(*state)));
            }
        }
    }
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn malformed_last_batch_cannot_publish_a_preceding_successful_batch() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture.sweep("s", PARTITION, 0, 0, 0).await?;
    fixture.outcome("s", b"last", "complete", 0, None).await?;
    let db = fixture.reader(1).await?;
    let cancel = CancellationToken::new();
    let mut keys = vec![vec![0]; 64];
    keys.extend(owned(&[b"last"]));
    let valid = read_scopes(db.snapshot().await?, "s", &keys, &cancel).await?;
    check_eq!(valid.rows.len(), 65);
    check!(valid.rows.last().is_some_and(|r| r.observation.is_some()));
    for (name, time) in [("unknown", 1), ("failed", -1)] {
        fixture.set_outcome("s", b"last", name, time, None).await?;
        let result = read_scopes(db.snapshot().await?, "s", &keys, &cancel).await;
        check!(matches!(
            result,
            Err(ScopeExportError::Store(StoreError::StoredRow))
        ));
        reacquire(&db).await?;
    }
    fixture.finish().await
}
