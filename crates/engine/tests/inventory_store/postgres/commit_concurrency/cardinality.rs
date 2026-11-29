use super::*;
use inventory_core::inventory::ScopeOutcome;

const OLD_ACTIVE_PLAN: &str = "EXPLAIN (ANALYZE,BUFFERS,COSTS OFF,TIMING OFF) \
    SELECT DISTINCT sweep_id FROM inventory.work_queue \
    WHERE state IN(0,1) AND substring(scope_key FROM 5 FOR 12)=$1 ORDER BY sweep_id LIMIT 2";

const ACTIVE_PLAN: &str = "EXPLAIN (ANALYZE,BUFFERS,COSTS OFF,TIMING OFF) \
    WITH first AS MATERIALIZED (\
    SELECT sweep_id FROM inventory.work_queue \
    WHERE state IN(0,1) AND substring(scope_key FROM 5 FOR 12)=$1 \
    ORDER BY sweep_id LIMIT 1) \
    SELECT sweep_id FROM first UNION ALL \
    SELECT other.sweep_id FROM first f CROSS JOIN LATERAL (\
    SELECT sweep_id FROM inventory.work_queue \
    WHERE state IN(0,1) AND substring(scope_key FROM 5 FOR 12)=$1 AND sweep_id>f.sweep_id \
    ORDER BY sweep_id LIMIT 1) other";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn one_account_with_23000_scopes_uses_bounded_identity_seeks_and_pending_completion_index()
-> TestResult {
    run(async |store, pool, _| {
        let sweep = SweepId::new("wide-account".into())?;
        store.create_sweep_manifest(&sweep, A).await?;
        let template = work(sweep.as_str(), A, &[])?;
        let works = (0..23_000).map(|index| {
            Ok(WorkSpec::new(sweep.clone(), ScopeKey::new(
                template.scope().account().clone(), template.scope().region().clone(),
                template.scope().service().clone(), template.scope().operation().clone(),
                Some(key(A, &format!("parent-{index:05}"))?),
            )?, None, Vec::new())?)
        }).collect::<TestResult<Vec<_>>>()?;
        store.seed_works(&works).await?;
        sqlx::query("VACUUM ANALYZE inventory.work_queue").execute(pool).await?;
        assert_eq!(store.discover_active_sweep_for(&AccountId::parse(A)?).await?, Some(sweep.clone()));
        for (label, statement) in [("old-distinct-active-23000", OLD_ACTIVE_PLAN), ("bounded-active-seeks-23000", ACTIVE_PLAN)] {
            let plan: Vec<String> = sqlx::query_scalar(statement).bind(A.as_bytes()).fetch_all(pool).await?;
            eprintln!("{label}\n{}", plan.join("\n"));
            if label == "bounded-active-seeks-23000" {
                assert!(plan.iter().any(|line| line.contains("work_queue_active_account")));
                assert!(!plan.iter().any(|line| line.contains("Aggregate") || line.contains("Unique")));
            }
        }
        let leases = store.claim_batch(&sweep, 100, 10_000, 2).await?;
        assert_eq!(leases.len(), 2);
        assert_ne!(leases.first().map(|lease| lease.scope()), leases.last().map(|lease| lease.scope()));
        let mut leases = leases.into_iter();
        let first = leases.next().ok_or("first lease absent")?;
        let last = leases.next().ok_or("second lease absent")?;
        let mut guard = pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock_shared(14,2)").execute(&mut *guard).await?;
        let finished = tokio::time::timeout(Duration::from_secs(3), store.finish_scope(first, ScopeOutcome::Partial, 101, None)).await;
        guard.rollback().await?;
        finished??;
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.work_queue WHERE sweep_id=$1 AND state<>2").bind(sweep.as_str()).fetch_one(pool).await?;
        assert_eq!(pending, 22_999);
        // A near-completed traversal is the adversarial case for state<>2:
        // 22,999 historical rows must not be scanned to find its one live row.
        let scope: Vec<u8> = sqlx::query_scalar("SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 AND state=1 ORDER BY scope_key LIMIT 1")
            .bind(sweep.as_str()).fetch_one(pool).await?;
        sqlx::query("UPDATE inventory.work_queue SET state=2,lease_until=0 WHERE sweep_id=$1 AND scope_key<>$2")
            .bind(sweep.as_str()).bind(&scope).execute(pool).await?;
        sqlx::query("VACUUM ANALYZE inventory.work_queue").execute(pool).await?;
        let plan: Vec<String> = sqlx::query_scalar("EXPLAIN (ANALYZE,BUFFERS,COSTS OFF,TIMING OFF) \
            SELECT NOT EXISTS(SELECT 1 FROM inventory.work_queue WHERE sweep_id=$1 AND state<>2 AND scope_key<>$2)")
            .bind(sweep.as_str()).bind(&scope).fetch_all(pool).await?;
        eprintln!("pending-completion-near-drained-23000\n{}", plan.join("\n"));
        assert!(plan.iter().any(|line| line.contains("work_queue_pending_scope")));
        store.finish_scope(last, ScopeOutcome::Partial, 102, None).await?;
        assert_eq!(store.discover_active_sweep_for(&AccountId::parse(A)?).await?, None);
        Ok(())
    }).await
}
