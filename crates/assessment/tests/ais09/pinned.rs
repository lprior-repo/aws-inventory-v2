use super::fixture::{ACCOUNT, Fixture, PARTITION, TestResult, only, owned};
use inventory_assessment::snapshot::s09::read_scopes;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use inventory_read::pg::ScopedObservation;
use tokio_util::sync::CancellationToken;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn writer_committing_between_metadata_and_scope_query_is_invisible() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture.sweep("s", PARTITION, 7, 0, 0).await?;
    fixture
        .outcome("s", b"a", "failed", 8, Some("prior"))
        .await?;
    let db = fixture.reader(1).await?;
    let keys = owned(&[b"a", b"b"]);
    let cancel = CancellationToken::new();
    let mut writer = fixture.pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.scope_outcomes IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *writer)
        .await?;
    let snapshot = db.snapshot().await?;
    let concurrent = async {
        super::fixture::wait_for_outcome_read(&fixture.pool).await?;
        sqlx::query("UPDATE inventory.sweeps SET completed=1,ended_at=12 WHERE sweep_id='s'")
            .execute(&mut *writer)
            .await?;
        sqlx::query(
            "UPDATE inventory.scope_outcomes SET outcome='complete',detail=NULL,observed_at=11",
        )
        .execute(&mut *writer)
        .await?;
        sqlx::query("INSERT INTO inventory.scope_outcomes VALUES('s',$1,'partial',10,NULL)")
            .bind(b"b".as_slice())
            .execute(&mut *writer)
            .await?;
        writer.commit().await
    };
    let (export, committed) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(read_scopes(snapshot, "s", &keys, &cancel), concurrent)
    })
    .await?;
    committed?;
    let old = export?;
    check_eq!(old.metadata.ended_at, None);
    let [a, b] = old.rows.as_slice() else {
        return Err("expected both scopes".into());
    };
    check_eq!(
        a.observation.as_ref().map(|o| o.outcome),
        Some(ScopeOutcome::Failed)
    );
    check_eq!(b.observation, None);
    let fresh = read_scopes(db.snapshot().await?, "s", &keys, &cancel).await?;
    check_eq!(fresh.metadata.ended_at, Some(12));
    let [next_a, next_b] = fresh.rows.as_slice() else {
        return Err("missing committed scopes".into());
    };
    check_eq!(
        next_a.observation.as_ref().map(|o| o.outcome),
        Some(ScopeOutcome::Complete)
    );
    check_eq!(
        next_b.observation.as_ref().map(|o| o.outcome),
        Some(ScopeOutcome::Partial)
    );
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn pinned_reader_repeats_old_evidence_and_next_reader_sees_commits() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture.sweep("s", PARTITION, 7, 0, 0).await?;
    fixture
        .outcome("s", b"a", "failed", 8, Some("original"))
        .await?;
    let db = fixture.reader(2).await?;
    let cancel = CancellationToken::new();
    let keys = owned(&[b"a", b"b"]);
    let first = db.snapshot().await?;
    let mut second = db.snapshot().await?;
    let (before, _) = second.sweep_metadata("s").await?.ok_or("missing sweep")?;
    fixture.complete_sweep("s", 12).await?;
    fixture.set_outcome("s", b"a", "complete", 11, None).await?;
    fixture.outcome("s", b"b", "partial", 10, None).await?;
    for snapshot in [first, second] {
        let old = read_scopes(snapshot, "s", &keys, &cancel).await?;
        check_eq!(old.metadata, before);
        check_eq!(old.metadata.account, AccountId::parse(ACCOUNT)?);
        check_eq!(old.metadata.partition, PARTITION);
        check_eq!(old.metadata.sweep_id, "s");
        check_eq!(old.metadata.started_at, 7);
        check!(!old.metadata.completed);
        check_eq!(old.metadata.ended_at, None);
        let [a, b] = old.rows.as_slice() else {
            return Err("expected two scopes".into());
        };
        check_eq!(a.key, b"a");
        check_eq!(
            a.observation,
            Some(ScopedObservation {
                outcome: ScopeOutcome::Failed,
                observed_at: 8,
                detail: Some("original".into()),
            })
        );
        check_eq!(b.key, b"b");
        check_eq!(b.observation, None);
    }
    let new = read_scopes(db.snapshot().await?, "s", &keys, &cancel).await?;
    check!(new.metadata.completed);
    check_eq!(new.metadata.ended_at, Some(12));
    let outcomes: Vec<_> = new
        .rows
        .iter()
        .map(|row| row.observation.as_ref().map(|o| o.outcome))
        .collect();
    check_eq!(
        outcomes,
        [Some(ScopeOutcome::Complete), Some(ScopeOutcome::Partial)]
    );
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL via inventory-harness postgres fixture"]
async fn outcome_for_another_sweep_is_not_evidence_for_this_sweep() -> TestResult {
    let fixture = Fixture::empty().await?;
    fixture.sweep("s", "aws-cn", 0, 0, 1).await?;
    fixture.sweep("other", PARTITION, 0, 1, 1).await?;
    fixture.outcome("other", b"a", "complete", 1, None).await?;
    let db = fixture.reader(1).await?;
    let keys = owned(&[b"a"]);
    let export = read_scopes(db.snapshot().await?, "s", &keys, &CancellationToken::new()).await?;
    check_eq!(export.metadata.partition, "aws-cn");
    check_eq!(export.metadata.ended_at, Some(0));
    check!(export.metadata.completed);
    let row = only(&export.rows)?;
    check_eq!(row.key, b"a");
    check_eq!(row.observation, None);
    fixture.finish().await
}
