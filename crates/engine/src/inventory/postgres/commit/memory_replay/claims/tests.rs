use super::{acquire, encode_scope, validate_continuity, window_len};
use crate::inventory::{
    BatchCommit, MAX_COMMIT_BATCH_PAGES, PageCommit, ScopeFinish, StoreError, SweepId, WorkCommit,
    WorkLease, WorkSpec,
};
use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
};
use sqlx::{Connection, PgConnection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn scope(index: usize) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse(&format!("DescribeScope{index}"))?,
        None,
    )?)
}

fn lease(index: usize, token: Option<Vec<u8>>) -> TestResult<WorkLease> {
    Ok(WorkLease {
        sweep: SweepId::new("shadow-window".into())?,
        payload: crate::inventory::work::LeasePayload::shared(
            scope(index)?,
            vec![1, 2],
            Vec::new(),
        ),
        generation: 999, // RAM generation is never the PostgreSQL fence.
        token: token.map(Into::into),
        lease_until_ms: 999,
        pending_work: None,
        coordinator: None,
    })
}

fn finish(index: usize, token: Option<Vec<u8>>) -> TestResult<WorkCommit> {
    Ok(WorkCommit::Finish(ScopeFinish {
        lease: lease(index, token)?,
        observed_at_ms: 10,
        outcome: ScopeOutcome::Complete,
        detail: None,
    }))
}

fn parent() -> TestResult<WorkCommit> {
    let lease = lease(10, None)?;
    let child = WorkSpec::new(lease.sweep().clone(), scope(20)?, None, Vec::new())?;
    Ok(WorkCommit::Page(BatchCommit {
        page: PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            children: vec![child],
            done: true,
            observed_at_ms: 10,
        },
        keep_ms: None,
    }))
}

#[test]
fn a_seed_slice_child_admission_and_repeated_scope_are_window_boundaries() -> TestResult {
    let work = [
        finish(9, None)?,
        parent()?,
        finish(20, None)?,
        finish(20, Some(vec![7]))?,
        finish(6, None)?,
    ];
    assert_eq!(window_len(&work)?, 2); // includes the child-producing parent
    assert_eq!(window_len(work.get(..1).ok_or("seed boundary")?)?, 1);
    assert_eq!(
        window_len(work.get(2..).ok_or("remaining after parent")?)?,
        1
    );
    assert_eq!(
        window_len(work.get(3..).ok_or("remaining continuation")?)?,
        2
    );
    assert!(window_len(&[]).is_err());
    Ok(())
}

#[test]
fn independent_scopes_reduce_claim_statements_to_bounded_window_count() -> TestResult {
    let work = (0..MAX_COMMIT_BATCH_PAGES + 1)
        .map(|index| finish(index, None))
        .collect::<TestResult<Vec<_>>>()?;
    let first = window_len(&work)?;
    assert_eq!(first, MAX_COMMIT_BATCH_PAGES);
    assert_eq!(window_len(work.get(first..).ok_or("remaining window")?)?, 1);
    assert_eq!(work.len() - 2, MAX_COMMIT_BATCH_PAGES - 1);
    Ok(())
}

#[test]
fn reclaimed_retained_scope_is_rejected_before_sql() -> TestResult {
    let WorkCommit::Page(mut continuing) = parent()? else {
        return Err("expected fixture page".into());
    };
    continuing.page.children.clear();
    continuing.page.next_token = Some(vec![7]);
    continuing.page.continuation_digest = Some([7; 32]);
    continuing.page.done = false;
    continuing.keep_ms = Some(20);
    let WorkCommit::Finish(mut retained) = finish(10, Some(vec![7]))? else {
        return Err("expected retained fixture".into());
    };
    retained.lease.lease_until_ms = 1000;
    let mut work = [WorkCommit::Page(continuing), WorkCommit::Finish(retained)];
    assert!(validate_continuity(&work).is_ok());
    let Some(WorkCommit::Finish(retained)) = work.last_mut() else {
        return Err("retained finish vanished".into());
    };
    retained.lease.generation += 1;
    assert!(matches!(
        validate_continuity(&work),
        Err(StoreError::Invalid(_))
    ));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn claims_bind_nullable_cursor_and_return_ready_and_retained_leases_in_input_order()
-> TestResult {
    let admin = inventory_harness::postgres::admin_url()?;
    let db = inventory_harness::postgres::TestDatabase::create(&admin).await?;
    let result = claim_fixture(db.url()).await;
    let cleanup = db.finish().await;
    result?;
    cleanup?;
    Ok(())
}

async fn claim_fixture(url: &str) -> TestResult {
    let mut conn = PgConnection::connect(url).await?;
    sqlx::query("CREATE SCHEMA inventory")
        .execute(&mut conn)
        .await?;
    sqlx::query("CREATE TABLE inventory.work_queue (sweep_id text, scope_key bytea, token bytea, bindings bytea NOT NULL, context bytea NOT NULL, state bigint, generation bigint, authority_generation bigint, authority_complete bigint, lease_until bigint, authority_key bytea, PRIMARY KEY(sweep_id,scope_key))")
        .execute(&mut conn).await?;
    let mut tx = conn.begin().await?;
    let WorkCommit::Finish(mut retained) = finish(10, Some(vec![7]))? else {
        return Err("expected retained fixture".into());
    };
    retained.lease.lease_until_ms = 77;
    let work = [finish(20, None)?, WorkCommit::Finish(retained)];
    let sweep = work.first().ok_or("work vanished")?.lease().sweep();
    for (item, state, generation, deadline) in [
        (work.first().ok_or("ready work missing")?, 0i64, 0i64, 0i64),
        (work.last().ok_or("retained work missing")?, 1, 4, 77),
    ] {
        let lease = item.lease();
        sqlx::query("INSERT INTO inventory.work_queue(sweep_id,scope_key,token,bindings,context,state,generation,authority_generation,authority_complete,lease_until) VALUES($1,$2,$3,$4,$5,$6,$7,$7,0,$8)")
            .bind(sweep.as_str())
            .bind(encode_scope(lease.scope())?)
            .bind(lease.token())
            .bind(lease.bindings())
            .bind(lease.context())
            .bind(state)
            .bind(generation)
            .bind(deadline)
            .execute(&mut *tx)
            .await?;
    }
    let claimed = acquire(&mut tx, sweep, &work).await?;
    assert!(matches!(claimed.as_slice(), [ready, retained]
        if ready.scope() == &scope(20)? && ready.generation() == 1 && ready.lease_until_ms == 999
            && retained.scope() == &scope(10)? && retained.generation() == 4
            && retained.lease_until_ms == 77 && retained.token() == Some([7].as_slice())));

    let WorkCommit::Finish(mut bad_cursor) = finish(10, Some(vec![8]))? else {
        return Err("expected invalid cursor fixture".into());
    };
    bad_cursor.lease.lease_until_ms = 77;
    let bad = [finish(20, None)?, WorkCommit::Finish(bad_cursor)];
    assert!(matches!(
        acquire(&mut tx, sweep, &bad).await,
        Err(StoreError::StaleLease)
    ));
    tx.rollback().await?;
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue")
        .fetch_one(&mut conn)
        .await?;
    assert_eq!(rows, 0);
    conn.close().await?;
    Ok(())
}
