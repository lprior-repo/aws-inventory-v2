use super::fixture::{Fixture, PARTITION, TestResult, owned, reacquire};
use inventory_assessment::snapshot::s09::{ScopeExportError, read_scopes};
use inventory_read::StoreError;
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn no_observations_preserves_every_key_at_exact_request_limits() -> TestResult {
    let fixture = Fixture::empty().await?;
    let id = "s".repeat(128);
    fixture.sweep(&id, "aws-us-gov", 1, 0, 0).await?;
    let db = fixture.reader(1).await?;
    let mut keys: Vec<_> = (0..4095_u16)
        .map(|key| key.to_be_bytes().to_vec())
        .collect();
    keys.push(vec![0; 16_384]);
    let cancel = CancellationToken::new();
    let export = read_scopes(db.snapshot().await?, &id, &keys, &cancel).await?;
    check_eq!(export.rows.len(), 4096);
    for (row, key) in export.rows.iter().zip(&keys) {
        check_eq!(row.key, key.as_slice());
        check_eq!(row.observation, None);
    }
    keys.push(vec![1]);
    for invalid in [keys, vec![], vec![vec![]], vec![vec![1; 16_385]]] {
        let result = read_scopes(db.snapshot().await?, &id, &invalid, &cancel).await;
        check!(matches!(result, Err(ScopeExportError::InvalidRequest)));
    }
    reacquire(&db).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn missing_sweep_is_distinct_from_invalid_request_and_bad_persisted_metadata() -> TestResult {
    let fixture = Fixture::empty().await?;
    let db = fixture.reader(1).await?;
    let keys = owned(&[b"a"]);
    let cancel = CancellationToken::new();
    for id in ["", "bad\0id", "a\n", "\u{7f}", &"s".repeat(129)] {
        let result = read_scopes(db.snapshot().await?, id, &keys, &cancel).await;
        check!(matches!(result, Err(ScopeExportError::InvalidRequest)));
    }
    let missing = read_scopes(db.snapshot().await?, "s", &keys, &cancel).await;
    check!(matches!(missing, Err(ScopeExportError::UnknownSweep)));
    for (id, partition, start, end, status) in [
        ("partition", "aws-unknown", 1, 0, 0),
        ("start", PARTITION, -1, 0, 0),
        ("end", PARTITION, 1, -1, 1),
        ("status", PARTITION, 1, 0, 2),
        ("unfinished", PARTITION, 1, 2, 0),
    ] {
        fixture.sweep(id, partition, start, end, status).await?;
        let result = read_scopes(db.snapshot().await?, id, &keys, &cancel).await;
        check!(matches!(
            result,
            Err(ScopeExportError::Store(StoreError::StoredRow))
        ));
    }
    reacquire(&db).await?;
    fixture.finish().await
}
