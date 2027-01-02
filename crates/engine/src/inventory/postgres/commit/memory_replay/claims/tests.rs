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
        generation: 1,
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
        carry_forward: None,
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
    assert_eq!(window_len(&work)?, 2);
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
    retained.lease.lease_until_ms = 1001;
    retained.observed_at_ms = 1000;
    let mut work = [WorkCommit::Page(continuing), WorkCommit::Finish(retained)];
    let renewed = [super::LeaseFence {
        offset: 1,
        generation: 1,
        change: super::LeaseChange::Renew {
            previous_until: 1000,
            until: 1001,
        },
    }];
    assert!(validate_continuity(&work, &renewed).is_ok());
    assert!(matches!(
        validate_continuity(&work, &[]),
        Err(StoreError::Invalid(_))
    ));
    let Some(WorkCommit::Finish(finish_retained)) = work.last_mut() else {
        return Err("retained finish vanished".into());
    };
    finish_retained.lease.generation = 3;
    assert!(matches!(
        validate_continuity(&work, &renewed),
        Err(StoreError::StaleLease)
    ));
    assert!(matches!(
        validate_continuity(&work, &[]),
        Err(StoreError::Invalid(_))
    ));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn claims_preserve_exact_ready_and_retained_fences_after_reopen() -> TestResult {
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
    let sweep = SweepId::new("shadow-window".into())?;
    let [ready, retained] = claim_pair(1, 4, 7)?;
    seed_claim(&mut conn, ready.lease(), 0, 0, 0).await?;
    seed_claim(&mut conn, retained.lease(), 1, 4, 77).await?;

    for bad in [
        claim_pair(3, 4, 7)?,
        claim_pair(1, 3, 7)?,
        claim_pair(1, 5, 7)?,
        claim_pair(1, 4, 8)?,
        timed_pair(77, 100)?,
        timed_pair(10, 76)?,
    ] {
        let mut tx = conn.begin().await?;
        assert!(matches!(
            acquire(&mut tx, &sweep, &bad).await,
            Err(StoreError::StaleLease)
        ));
        tx.rollback().await?;
    }
    assert_eq!(queue_fence(&mut conn, &ready).await?, (0, 0, 0, 0, 0, None));
    assert_eq!(
        queue_fence(&mut conn, &retained).await?,
        (1, 4, 4, 0, 77, Some(vec![7]))
    );

    let work = [ready, retained];
    let mut tx = conn.begin().await?;
    let claimed = acquire(&mut tx, &sweep, &work).await?;
    assert!(matches!(claimed.as_slice(), [next_ready, next_retained]
        if next_ready.scope() == &scope(20)? && next_ready.generation() == 1 && next_ready.lease_until_ms == 999
            && next_retained.scope() == &scope(10)? && next_retained.generation() == 4
            && next_retained.lease_until_ms == 100 && next_retained.token() == Some([7].as_slice())));
    tx.commit().await?;
    conn.close().await?;

    let mut reader = PgConnection::connect(url).await?;
    let [ready_ref, retained_ref] = &work;
    assert_eq!(
        queue_fence(&mut reader, ready_ref).await?,
        (1, 1, 1, 1, 999, None)
    );
    assert_eq!(
        queue_fence(&mut reader, retained_ref).await?,
        (1, 4, 4, 0, 100, Some(vec![7]))
    );
    reader.close().await?;
    Ok(())
}

fn claim_pair(
    ready_generation: i64,
    retained_generation: i64,
    token: u8,
) -> TestResult<[WorkCommit; 2]> {
    let WorkCommit::Finish(mut ready) = finish(20, None)? else {
        return Err("expected ready fixture".into());
    };
    let WorkCommit::Finish(mut retained) = finish(10, Some(vec![token]))? else {
        return Err("expected retained fixture".into());
    };
    ready.lease.generation = ready_generation;
    retained.lease.generation = retained_generation;
    retained.lease.lease_until_ms = 100;
    Ok([WorkCommit::Finish(ready), WorkCommit::Finish(retained)])
}

fn timed_pair(observed: i64, deadline: i64) -> TestResult<[WorkCommit; 2]> {
    let [ready, WorkCommit::Finish(mut retained)] = claim_pair(1, 4, 7)? else {
        return Err("expected retained fixture".into());
    };
    retained.observed_at_ms = observed;
    retained.lease.lease_until_ms = deadline;
    Ok([ready, WorkCommit::Finish(retained)])
}

async fn seed_claim(
    conn: &mut PgConnection,
    lease: &WorkLease,
    state: i64,
    generation: i64,
    deadline: i64,
) -> TestResult {
    sqlx::query("INSERT INTO inventory.work_queue(sweep_id,scope_key,token,bindings,context,state,generation,authority_generation,authority_complete,lease_until) VALUES($1,$2,$3,$4,$5,$6,$7,$7,0,$8)")
        .bind(lease.sweep().as_str())
        .bind(encode_scope(lease.scope())?)
        .bind(lease.token())
        .bind(lease.bindings())
        .bind(lease.context())
        .bind(state)
        .bind(generation)
        .bind(deadline)
        .execute(conn)
        .await?;
    Ok(())
}

type QueueFence = (i64, i64, i64, i64, i64, Option<Vec<u8>>);

async fn queue_fence(conn: &mut PgConnection, work: &WorkCommit) -> TestResult<QueueFence> {
    let lease = work.lease();
    Ok(sqlx::query_as(
        "SELECT state,generation,authority_generation,authority_complete,lease_until,token FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key=$2",
    )
    .bind(lease.sweep().as_str())
    .bind(encode_scope(lease.scope())?)
    .fetch_one(conn)
    .await?)
}
