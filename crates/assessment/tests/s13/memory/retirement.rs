use super::{
    INVENTORY_OBSERVED_AT, TestResult, assert_durable_inventory_parity, assert_scope_member,
    inventory_child_work, inventory_resource, inventory_scope, inventory_work, terminal_page,
};
use inventory_core::inventory::{AccountId, ScopeOutcome};
use inventory_engine::inventory::{
    PgStore, ProjectionAck, ProjectionStore, SweepId, SweepPartition, SweepPlan, SweepSelection,
    SweepSelectionMode, SweepSummary, WorkSpec, decode_scope_key,
};
use sqlx::{PgPool, Row};

const RESUME_CURSOR: &[u8] = b"missing-prefix";
const FIRST_MISS_AT: i64 = 2_100;

type Backend<'a> = (&'a PgStore, &'a PgPool, [i64; 2]);

pub(super) async fn assert_after_reopen(
    backends: [Backend<'_>; 2],
    account: &AccountId,
    observed: &SweepId,
) -> TestResult {
    terminal_sweep(
        backends,
        account,
        "token-seeded-terminal",
        1_900,
        Some(RESUME_CURSOR),
        0,
        (INVENTORY_OBSERVED_AT, 1_600),
    )
    .await?;
    for (_, pool, _) in backends {
        assert_resource_scopes(
            pool,
            account,
            observed,
            Some((0, "", INVENTORY_OBSERVED_AT)),
        )
        .await?;
        assert_scope_member(pool, account, observed, Some((0, ""))).await?;
    }

    let [(_, normal, _), (_, replay, _)] = backends;
    let (root_completed_at, child_completed_at) =
        explicit_complete(backends, account, observed).await?;
    assert_durable_inventory_parity(normal, replay).await?;
    for (_, pool, _) in backends {
        assert_resource_scopes(
            pool,
            account,
            observed,
            Some((0, "", INVENTORY_OBSERVED_AT)),
        )
        .await?;
        assert_scope_member(pool, account, observed, Some((0, ""))).await?;
    }

    let first = terminal_sweep(
        backends,
        account,
        "first-miss",
        FIRST_MISS_AT,
        None,
        0,
        (root_completed_at, child_completed_at),
    )
    .await?;
    assert_durable_inventory_parity(normal, replay).await?;
    for (_, pool, _) in backends {
        assert_resource_scopes(
            pool,
            account,
            observed,
            Some((1, first.as_str(), FIRST_MISS_AT)),
        )
        .await?;
        assert_scope_member(pool, account, observed, Some((1, first.as_str()))).await?;
    }

    terminal_sweep(
        backends,
        account,
        "second-miss",
        3_100,
        None,
        2,
        (FIRST_MISS_AT, child_completed_at),
    )
    .await?;
    assert_durable_inventory_parity(normal, replay).await?;
    for (store, pool, revisions) in backends {
        assert_resource_scopes(pool, account, observed, None).await?;
        assert_scope_member(pool, account, observed, None).await?;
        let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources")
            .fetch_one(pool)
            .await?;
        assert_eq!(remaining, 0);
        assert_retirement_projection_changes(store, account, revisions).await?;
    }
    Ok(())
}

async fn terminal_sweep(
    backends: [Backend<'_>; 2],
    account: &AccountId,
    id: &str,
    at: i64,
    cursor: Option<&[u8]>,
    deleted: u64,
    (last_complete, child_completed_at): (i64, i64),
) -> TestResult<SweepId> {
    let sweep = SweepId::new(id.to_owned())?;
    let work = inventory_work(account, &sweep, cursor)?;
    let plan = cursor
        .is_none()
        .then(|| retirement_plan(backends[0].0, account, std::slice::from_ref(&work)))
        .transpose()?;
    let prefix = if cursor.is_some() { 0 } else { 1 };
    for (store, pool, _) in backends {
        if let Some(plan) = &plan {
            store
                .create_sweep_manifest_with_plan(&sweep, account, plan)
                .await?;
        } else {
            store
                .create_sweep_manifest(&sweep, account.as_str())
                .await?;
        }
        store.seed_works(std::slice::from_ref(&work)).await?;
        let lease = store
            .claim(&sweep, at, 5_000)
            .await?
            .ok_or("missing lease")?;
        assert_eq!(lease.scope(), work.scope());
        assert_eq!(lease.generation(), 1);
        assert_eq!(lease.token(), cursor);
        assert_eq!(lease.bindings(), work.bindings());
        let receipt = store.commit_page(terminal_page(lease, at, None)).await?;
        assert_eq!(receipt.next_generation, None);
        assert!(!receipt.repeated_token);
        assert_eq!(receipt.stats.resources_deleted, deleted);
        assert_eq!(
            store.sweep_summary(&sweep).await?,
            SweepSummary {
                complete_scopes: 1,
                unobserved_scopes: 1,
                ..SweepSummary::default()
            }
        );
        assert_terminal(pool, &work, at, prefix, false, last_complete).await?;
        let omitted = sqlx::query(
            "SELECT scope_key,observed_at FROM inventory.scope_outcomes WHERE sweep_id=$1 AND outcome='unobserved'",
        )
        .bind(sweep.as_str())
        .fetch_one(pool)
        .await?;
        assert_eq!(
            decode_scope_key(omitted.try_get("scope_key")?)?,
            inventory_scope(account, "ListThings1")?
        );
        assert_eq!(
            omitted.try_get::<i64, _>("observed_at")?,
            child_completed_at
        );
    }
    Ok(sweep)
}

async fn explicit_complete(
    backends: [Backend<'_>; 2],
    account: &AccountId,
    observed: &SweepId,
) -> TestResult<(i64, i64)> {
    let at = 2_000;
    let root_completed_at = at + 2;
    let child_completed_at = at + 3;
    let sweep = SweepId::new("explicit-complete".to_owned())?;
    let root = inventory_work(account, &sweep, None)?;
    let child = inventory_child_work(account, &sweep)?;
    let works = [root, child];
    let [root, child] = &works;
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Selected,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &["example".to_owned()],
    )?;
    let plan = SweepPlan::new(
        selection,
        *backends[0].0.registry().digest(),
        works.iter().map(WorkSpec::scope),
    )?;
    for (store, pool, _) in backends {
        store
            .create_sweep_manifest_with_plan(&sweep, account, &plan)
            .await?;
        store.seed_works(&works).await?;
        let authority: Vec<u8> = sqlx::query_scalar(
            "SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 ORDER BY scope_key LIMIT 1",
        )
        .bind(sweep.as_str())
        .fetch_one(pool)
        .await?;
        sqlx::query("UPDATE inventory.work_queue SET authority_key=$2 WHERE sweep_id=$1")
            .bind(sweep.as_str())
            .bind(&authority)
            .execute(pool)
            .await?;

        let leases = store
            .claim_batch(&sweep, at, 5_000, u16::try_from(works.len())?)
            .await?;
        assert_eq!(leases.len(), works.len());
        for lease in leases {
            let work = works
                .iter()
                .find(|work| work.scope() == lease.scope())
                .ok_or("claimed unexpected shared-authority work")?;
            assert_eq!(lease.generation(), 1);
            assert_eq!(lease.token(), work.token());
            assert_live_inventory(pool, account, observed).await?;
            store
                .finish_scope(
                    lease,
                    ScopeOutcome::Complete,
                    if work.scope() == root.scope() {
                        root_completed_at
                    } else {
                        child_completed_at
                    },
                    None,
                )
                .await?;
            assert_live_inventory(pool, account, observed).await?;
        }
        assert_shared_authority_completion(pool, &sweep, root, child).await?;
        assert_eq!(
            store.sweep_summary(&sweep).await?,
            SweepSummary {
                complete_scopes: 2,
                ..SweepSummary::default()
            }
        );
        assert_live_inventory(pool, account, observed).await?;
    }
    Ok((root_completed_at, child_completed_at))
}

fn retirement_plan(
    store: &PgStore,
    account: &AccountId,
    roots: &[WorkSpec],
) -> TestResult<SweepPlan> {
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    Ok(SweepPlan::new(
        selection,
        *store.registry().digest(),
        roots.iter().map(WorkSpec::scope),
    )?)
}

async fn assert_live_inventory(
    pool: &PgPool,
    account: &AccountId,
    observed: &SweepId,
) -> TestResult {
    assert_resource_scopes(
        pool,
        account,
        observed,
        Some((0, "", INVENTORY_OBSERVED_AT)),
    )
    .await?;
    assert_scope_member(pool, account, observed, Some((0, ""))).await?;
    let resources: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources")
        .fetch_one(pool)
        .await?;
    assert_eq!(resources, 2);
    Ok(())
}

async fn assert_shared_authority_completion(
    pool: &PgPool,
    sweep: &SweepId,
    root: &WorkSpec,
    child: &WorkSpec,
) -> TestResult {
    let rows = sqlx::query(
        "SELECT w.scope_key,w.authority_key,w.state,w.generation,w.authority_generation, \
         w.authority_complete,w.token,o.outcome FROM inventory.work_queue w \
         JOIN inventory.scope_outcomes o USING (sweep_id,scope_key) \
         WHERE w.sweep_id=$1 ORDER BY w.scope_key",
    )
    .bind(sweep.as_str())
    .fetch_all(pool)
    .await?;
    assert_eq!(rows.len(), 2);
    let [first, second] = rows.as_slice() else {
        return Err("expected both shared-authority work rows".into());
    };
    let first_scope = decode_scope_key(first.try_get("scope_key")?)?;
    let second_scope = decode_scope_key(second.try_get("scope_key")?)?;
    let authority = first.try_get::<&[u8], _>("authority_key")?;
    assert!(!authority.is_empty());
    assert_eq!(authority, second.try_get::<&[u8], _>("authority_key")?);
    for (row, scope) in [(first, &first_scope), (second, &second_scope)] {
        let work = if scope == root.scope() {
            root
        } else if scope == child.scope() {
            child
        } else {
            return Err("shared authority contains unexpected work".into());
        };
        assert_eq!(scope, work.scope());
        assert_eq!(row.try_get::<i64, _>("state")?, 2);
        assert_eq!(row.try_get::<i64, _>("generation")?, 1);
        assert_eq!(row.try_get::<i64, _>("authority_generation")?, 1);
        assert_eq!(row.try_get::<&str, _>("outcome")?, "complete");
        assert_eq!(row.try_get::<Option<&[u8]>, _>("token")?, work.token());
        assert_eq!(
            row.try_get::<i64, _>("authority_complete")?,
            if work.token().is_none() { 1 } else { 0 }
        );
    }
    assert_ne!(
        first.try_get::<i64, _>("authority_complete")?,
        second.try_get::<i64, _>("authority_complete")?
    );
    Ok(())
}

async fn assert_terminal(
    pool: &PgPool,
    work: &WorkSpec,
    at: i64,
    prefix: i64,
    retains_cursor: bool,
    last_complete: i64,
) -> TestResult {
    let rows = sqlx::query(
        "SELECT w.scope_key,coalesce(nullif(w.authority_key,''::bytea),w.scope_key) AS authority,\n                  w.state,w.generation,w.authority_generation,w.authority_complete,w.token,
         w.lease_until,w.last_complete,o.outcome,o.observed_at,s.completed,s.ended_at\n         FROM inventory.work_queue w JOIN inventory.scope_outcomes o USING (sweep_id,scope_key)\n         JOIN inventory.sweeps s USING (sweep_id) WHERE w.sweep_id=$1 LIMIT 2",
    )
    .bind(work.sweep().as_str())
    .fetch_all(pool)
    .await?;
    let [row] = rows.as_slice() else {
        return Err("expected one durable terminal queue row with its outcome".into());
    };
    assert_eq!(&decode_scope_key(row.try_get("scope_key")?)?, work.scope());
    assert_eq!(&decode_scope_key(row.try_get("authority")?)?, work.scope());
    assert_eq!(row.try_get::<i64, _>("state")?, 2);
    assert_eq!(row.try_get::<i64, _>("generation")?, 1);
    assert_eq!(row.try_get::<i64, _>("authority_generation")?, 1);
    assert_eq!(row.try_get::<i64, _>("authority_complete")?, prefix);
    if retains_cursor {
        assert_eq!(
            row.try_get::<Option<&[u8]>, _>("token")?,
            Some(RESUME_CURSOR)
        );
    } else {
        assert_eq!(row.try_get::<Option<&[u8]>, _>("token")?, None);
    }
    assert_eq!(row.try_get::<i64, _>("lease_until")?, 0);
    assert_eq!(row.try_get::<i64, _>("last_complete")?, last_complete);
    assert_eq!(row.try_get::<&str, _>("outcome")?, "complete");
    assert_eq!(row.try_get::<i64, _>("observed_at")?, at);
    assert_eq!(row.try_get::<i64, _>("completed")?, 1);
    assert_eq!(row.try_get::<i64, _>("ended_at")?, at);
    Ok(())
}

pub(super) async fn assert_resource_scopes(
    pool: &PgPool,
    account: &AccountId,
    observed: &SweepId,
    expected: Option<(i64, &str, i64)>,
) -> TestResult {
    let rows = sqlx::query(
        "SELECT account,region,kind,id,scope_key,observed_sweep,missing_complete,completed_sweep,last_seen\n         FROM inventory.resource_scopes ORDER BY id LIMIT 3",
    )
    .fetch_all(pool)
    .await?;
    let Some(expected) = expected else {
        assert!(rows.is_empty());
        return Ok(());
    };
    assert_eq!(rows.len(), 2);
    let root = inventory_scope(account, "ListThings0")?;
    for (row, id) in rows.iter().zip(["source", "target"]) {
        assert_eq!(row.try_get::<&str, _>("account")?, account.as_str());
        assert_eq!(row.try_get::<&str, _>("region")?, "us-east-1");
        assert_eq!(row.try_get::<&str, _>("kind")?, "AWS::Example::Kind0");
        assert_eq!(row.try_get::<&str, _>("id")?, id);
        assert_eq!(decode_scope_key(row.try_get("scope_key")?)?, root);
        assert_eq!(row.try_get::<&str, _>("observed_sweep")?, observed.as_str());
        assert_eq!(
            (
                row.try_get::<i64, _>("missing_complete")?,
                row.try_get::<&str, _>("completed_sweep")?,
                row.try_get::<i64, _>("last_seen")?,
            ),
            expected
        );
    }
    Ok(())
}

async fn assert_retirement_projection_changes(
    store: &PgStore,
    account: &AccountId,
    prior_revisions: [i64; 2],
) -> TestResult {
    let mut retired = store.drain_projection(3).await?;
    retired.sort_unstable_by(|left, right| left.key.cmp(&right.key));
    assert_eq!(retired.len(), 2);
    for ((change, id), prior_revision) in retired
        .iter()
        .zip(["source", "target"])
        .zip(prior_revisions)
    {
        let key = inventory_resource(account, "AWS::Example::Kind0", id)?;
        assert_eq!(change.key.as_ref(), Some(&key));
        assert!(change.revision > prior_revision);
        assert!(change.deleted);
        assert!(!change.full_rebuild);
        let ack = ProjectionAck::new(key, prior_revision)?;
        assert_eq!(store.ack_projection(ack).await?, 0);
    }
    let mut retained = store.drain_projection(3).await?;
    retained.sort_unstable_by(|left, right| left.key.cmp(&right.key));
    assert_eq!(retained, retired);
    Ok(())
}
