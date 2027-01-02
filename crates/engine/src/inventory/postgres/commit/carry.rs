use super::ScopeFinish;
use crate::inventory::work::transitions::encode_scope;
use crate::inventory::work::{ownership_scope_bytes, persisted_scope};
use crate::inventory::{StoreError, SweepId, WorkSpec};
use inventory_core::inventory::ScopeOutcome;
use sqlx::{Postgres, Transaction};

pub(super) async fn persist(
    tx: &mut Transaction<'_, Postgres>,
    item: &ScopeFinish,
    previous_sweep: &SweepId,
) -> Result<i64, StoreError> {
    let lease = &item.lease;
    let current_scope = encode_scope(lease.scope())?;
    let source = ownership_scope_bytes(lease.scope(), lease.bindings())?;
    let previous = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, i64)>(
        "SELECT w.bindings,w.context,o.outcome,o.observed_at FROM inventory.work_queue w JOIN inventory.scope_outcomes o ON o.sweep_id=w.sweep_id AND o.scope_key=w.scope_key JOIN inventory.sweeps s ON s.sweep_id=w.sweep_id JOIN inventory.sweep_plans p ON p.sweep_id=w.sweep_id JOIN inventory.sweep_plans current_plan ON current_plan.sweep_id=$2 WHERE w.sweep_id=$1 AND w.scope_key=$3 AND s.account=$4 AND s.completed=1 AND w.state=2 AND w.generation>0 AND w.authority_generation=w.generation AND w.last_complete>=0 AND o.outcome='complete' AND p.selection_mode='full' AND p.plan_complete AND p.planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes roots WHERE roots.sweep_id=p.sweep_id) AND current_plan.selection_mode='full' AND current_plan.plan_complete AND current_plan.authority_fingerprint=p.authority_fingerprint AND EXISTS(SELECT 1 FROM inventory.scope_members member WHERE member.child_scope=$6 AND member.work_scope_key=w.scope_key AND member.observed_sweep=w.sweep_id AND member.missing_complete=0 AND member.completed_sweep='') AND NOT EXISTS(SELECT 1 FROM inventory.work_queue incomplete WHERE incomplete.sweep_id=w.sweep_id AND incomplete.generation>0 AND (incomplete.state<>2 OR incomplete.authority_generation<>incomplete.generation OR NOT EXISTS(SELECT 1 FROM inventory.scope_outcomes done WHERE done.sweep_id=incomplete.sweep_id AND done.scope_key=incomplete.scope_key AND (done.outcome='complete' OR (done.outcome='unobserved' AND done.detail=$5)))))",
    )
    .bind(previous_sweep.as_str())
    .bind(lease.sweep().as_str())
    .bind(&current_scope)
    .bind(lease.scope().account().as_str())
    .bind(WorkSpec::REGION_UNAVAILABLE_DETAIL)
    .bind(&source)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StoreError::Invalid(
        "previous scope is not a compatible complete authority",
    ))?;
    if previous.0 != lease.bindings()
        || previous.1 != lease.context()
        || previous.2 != ScopeOutcome::Complete.as_str()
    {
        return Err(StoreError::Invalid("previous scope identity differs"));
    }
    let now_ms = crate::inventory::postgres::work::now()?;
    let current = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Option<Vec<u8>>)>(
        "SELECT bindings,context,admitted_by_scope FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key=$2 AND state=1 AND generation>0 AND authority_generation=generation AND lease_until>$3",
    )
    .bind(lease.sweep().as_str())
    .bind(&current_scope)
    .bind(now_ms)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(StoreError::CarryStaleLease)?;
    if current.0 != lease.bindings() || current.1 != lease.context() {
        return Err(StoreError::CarryStaleLease);
    }
    if persisted_scope(&current_scope)? != *lease.scope() {
        return Err(StoreError::Invalid("current scope key differs"));
    }
    if current.2.is_none() {
        return Err(StoreError::Invalid(
            "carried child scope has no admitting parent",
        ));
    }
    let Some((fingerprint, root)) = crate::inventory::postgres::work::load_work_scope_lineage(
        tx,
        lease.sweep(),
        &current_scope,
    )
    .await?
    else {
        return Err(StoreError::Invalid(
            "current scope has no full-sweep authority",
        ));
    };
    let resource_key = lease
        .scope()
        .parent()
        .ok_or(StoreError::Invalid("carried scope has no parent"))?;
    let admits_children: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory.scope_members WHERE account=$1 AND region=$2 AND scope_key=$3)",
    )
    .bind(lease.scope().account().as_str())
    .bind(lease.scope().region().as_str())
    .bind(&source)
    .fetch_one(&mut **tx)
    .await?;
    if admits_children {
        return Err(StoreError::Invalid(
            "carried scope admits child scopes that need their own read",
        ));
    }
    let resource_alive: Option<i64> = sqlx::query_scalar("SELECT last_changed FROM inventory.resources WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4")
        .bind(resource_key.account.as_str())
        .bind(resource_key.region.as_str())
        .bind(resource_key.kind.as_str())
        .bind(resource_key.id.as_str())
        .fetch_optional(&mut **tx)
        .await?;
    let Some(last_changed) = resource_alive else {
        return Err(StoreError::Invalid(
            "carried resource deleted since previous observation",
        ));
    };
    if last_changed > previous.3 {
        return Err(StoreError::Invalid(
            "carried resource changed since previous observation",
        ));
    }
    sqlx::query(
        "UPDATE inventory.resource_scopes SET observed_sweep=$1,work_scope_key=$2,planned_root_scope_key=$3,authority_fingerprint=$4,missing_complete=0,completed_sweep='' WHERE scope_key=$5 AND work_scope_key=$6 AND observed_sweep=$7 AND missing_complete=0 AND completed_sweep=''",
    )
    .bind(lease.sweep().as_str())
    .bind(&current_scope)
    .bind(&root)
    .bind(fingerprint.as_slice())
    .bind(&source)
    .bind(&current_scope)
    .bind(previous_sweep.as_str())
    .execute(&mut **tx)
    .await?;
    let uncarried: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory.resource_scopes WHERE scope_key=$1 AND missing_complete=0 AND observed_sweep<>$2)",
    )
    .bind(&source)
    .bind(lease.sweep().as_str())
    .fetch_one(&mut **tx)
    .await?;
    if uncarried {
        return Err(StoreError::Invalid(
            "carried scope has resources outside the previous sweep",
        ));
    }
    sqlx::query(
        "UPDATE inventory.tag_observations SET selected_sweep=$1,observation_sweep=$1,dedicated_sweep=$1,observed_at=$4,selected_observed_at=$4,dedicated_observed_at=$4 WHERE observation_scope=$2 AND observation_sweep=$3 AND selected_sweep=$3",
    )
    .bind(lease.sweep().as_str())
    .bind(&source)
    .bind(previous_sweep.as_str())
    .bind(previous.3)
    .execute(&mut **tx)
    .await?;
    Ok(previous.3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{
        CompleteCatalog, DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry, SweepId,
        SweepPartition, SweepPlan, SweepSelection, SweepSelectionMode, WorkSpec,
    };
    use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
    use inventory_harness::postgres::{TestDatabase, admin_url};
    use sqlx::Row;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    async fn store() -> TestResult<(TestDatabase, PgStore)> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let catalog_path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
        let catalog_bytes = std::fs::read(catalog_path)?;
        let catalog = CompleteCatalog::from_bytes(&catalog_bytes)?;
        let registry = SchemaRegistry::from_complete(&catalog)?;
        let store = PgStore::create_fresh(
            &DatabaseUrl::parse(database.url())?,
            registry,
            PgWriteConfig::default(),
        )
        .await?;
        Ok((database, store))
    }

    fn account() -> AccountId {
        AccountId::parse("123456789012").unwrap()
    }

    fn child_scope() -> ScopeKey {
        ScopeKey::new(
            account(),
            Region::parse("us-east-1").unwrap(),
            ServiceId::parse("lambda").unwrap(),
            OperationId::parse("ListAliases").unwrap(),
            Some(inventory_core::inventory::ResourceKey {
                account: account(),
                region: Region::parse("us-east-1").unwrap(),
                kind: inventory_core::inventory::Kind::parse("AWS::Lambda::Function").unwrap(),
                id: inventory_core::inventory::ResourceId::parse("fn-1").unwrap(),
            }),
        )
        .unwrap()
    }

    fn plan_for(store: &PgStore, sweep: &SweepId, scope: &ScopeKey) -> TestResult<SweepPlan> {
        let selection = SweepSelection::from_dimensions(
            SweepSelectionMode::Full,
            account(),
            SweepPartition::Aws,
            Vec::new(),
            &[],
        )?;
        Ok(SweepPlan::new(
            selection,
            *store.registry().digest(),
            [scope],
        )?)
    }

    async fn seed_previous(store: &PgStore, sweep: &SweepId, observed_at: i64) -> TestResult {
        let scope = child_scope();
        let encoded = encode_scope(&scope)?;
        let source = ownership_scope_bytes(&scope, &vec![1u8; 32])?;
        store
            .create_sweep_manifest_with_plan(sweep, &account(), &plan_for(store, sweep, &scope)?)
            .await?;
        sqlx::query("INSERT INTO inventory.sweeps(sweep_id,account,partition,started_at,ended_at,completed) VALUES($1,$2,'aws',$3,$4,1) ON CONFLICT(sweep_id) DO UPDATE SET completed=1")
            .bind(sweep.as_str()).bind(account().as_str()).bind(observed_at).bind(observed_at + 10)
            .execute(&store.pool).await?;
        sqlx::query("INSERT INTO inventory.work_queue(sweep_id,scope_key,token,bindings,context,state,generation,authority_generation,authority_complete,lease_until,last_complete,admitted_by_scope,planned_root_scope_key) VALUES($1,$2,NULL,$3,'',2,1,1,1,0,$4,$2,$2)")
            .bind(sweep.as_str()).bind(&encoded).bind(vec![1u8; 32]).bind(observed_at)
            .execute(&store.pool).await?;
        sqlx::query("INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES($1,$2,'complete',$3)")
            .bind(sweep.as_str()).bind(&encoded).bind(observed_at)
            .execute(&store.pool).await?;
        sqlx::query("INSERT INTO inventory.resources(account,region,kind,id,content_hash,first_seen,last_changed) VALUES($1,$2,$3,$4,$5,$6,$6) ON CONFLICT DO NOTHING")
            .bind(account().as_str()).bind("us-east-1").bind("AWS::Lambda::Function").bind("fn-1").bind(vec![9u8; 32]).bind(observed_at)
            .execute(&store.pool).await?;
        sqlx::query("INSERT INTO inventory.resource_scopes(account,region,kind,id,scope_key,work_scope_key,planned_root_scope_key,authority_fingerprint,last_seen,missing_complete,observed_sweep) VALUES($1,$2,$3,$4,$5,$6,$6,$7,$8,0,$9)")
            .bind(account().as_str()).bind("us-east-1").bind("AWS::Lambda::Function").bind("fn-1").bind(&encoded).bind(&source).bind([7u8; 32]).bind(observed_at).bind(sweep.as_str())
            .execute(&store.pool).await?;
        sqlx::query("INSERT INTO inventory.scope_members(account,region,scope_key,child_scope,member_id,work_scope_key,planned_root_scope_key,authority_fingerprint,missing_complete,observed_sweep) VALUES($1,$2,$3,$4,'alias-1',$5,$5,$6,0,$7)")
            .bind(account().as_str()).bind("us-east-1").bind(&encoded).bind(&encoded).bind(&source).bind([7u8; 32]).bind(sweep.as_str())
            .execute(&store.pool).await?;
        Ok(())
    }

    async fn claim_current(
        store: &PgStore,
        sweep: &SweepId,
    ) -> TestResult<crate::inventory::WorkLease> {
        let scope = child_scope();
        let work = WorkSpec::new(sweep.clone(), scope, None, vec![1u8; 32])?;
        store.seed_works(&[work]).await?;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis() as i64;
        let lease = store.claim(sweep, now_ms, 60_000).await?.expect("lease");
        Ok(lease)
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn carried_scope_matches_full_read_and_keeps_original_time() -> TestResult {
        let (_db, store) = store().await?;
        let previous = SweepId::new("carry-prev".to_owned())?;
        let current = SweepId::new("carry-cur".to_owned())?;
        seed_previous(&store, &previous, 42_000).await?;
        store
            .create_sweep_manifest_with_plan(
                &current,
                &account(),
                &plan_for(&store, &current, &child_scope())?,
            )
            .await?;
        let lease = claim_current(&store, &current).await?;
        store
            .carry_forward_scope(lease, &previous, 99_000, Some("carry"))
            .await?;
        let row: i64 = sqlx::query_scalar(
            "SELECT observed_at FROM inventory.scope_outcomes WHERE sweep_id=$1 AND scope_key=$2",
        )
        .bind(current.as_str())
        .bind(encode_scope(&child_scope())?)
        .fetch_one(&store.pool)
        .await?;
        assert_eq!(row, 42_000);
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn carried_scope_refused_when_previous_sweep_partial() -> TestResult {
        let (_db, store) = store().await?;
        let previous = SweepId::new("carry-partial".to_owned())?;
        let current = SweepId::new("carry-partial-cur".to_owned())?;
        seed_previous(&store, &previous, 42_000).await?;
        sqlx::query("UPDATE inventory.sweeps SET completed=FALSE WHERE sweep_id=$1")
            .bind(previous.as_str())
            .execute(&store.pool)
            .await?;
        store
            .create_sweep_manifest_with_plan(
                &current,
                &account(),
                &plan_for(&store, &current, &child_scope())?,
            )
            .await?;
        let lease = claim_current(&store, &current).await?;
        let error = store
            .carry_forward_scope(lease, &previous, 99_000, None)
            .await
            .expect_err("partial previous sweep must be refused");
        assert!(matches!(
            error,
            StoreError::Invalid("previous scope is not a compatible complete authority")
        ));
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn carried_scope_refused_when_bindings_differ() -> TestResult {
        let (_db, store) = store().await?;
        let previous = SweepId::new("carry-bind".to_owned())?;
        let current = SweepId::new("carry-bind-cur".to_owned())?;
        seed_previous(&store, &previous, 42_000).await?;
        store
            .create_sweep_manifest_with_plan(
                &current,
                &account(),
                &plan_for(&store, &current, &child_scope())?,
            )
            .await?;
        let scope = child_scope();
        let work = WorkSpec::new(current.clone(), scope, None, vec![2u8; 32])?;
        store.seed_works(&[work]).await?;
        let lease = store
            .claim(&current, 100_000, 60_000)
            .await?
            .expect("lease");
        let error = store
            .carry_forward_scope(lease, &previous, 99_000, None)
            .await
            .expect_err("partial previous sweep must be refused");
        assert!(matches!(
            error,
            StoreError::Invalid("previous scope is not a compatible complete authority")
        ));
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn third_scan_after_carried_second_scan_still_reads_changed_parent() -> TestResult {
        let (_db, store) = store().await?;
        let first = SweepId::new("carry-first".to_owned())?;
        let second = SweepId::new("carry-second".to_owned())?;
        let third = SweepId::new("carry-third".to_owned())?;
        seed_previous(&store, &first, 42_000).await?;
        store
            .create_sweep_manifest_with_plan(
                &second,
                &account(),
                &plan_for(&store, &second, &child_scope())?,
            )
            .await?;
        let lease = claim_current(&store, &second).await?;
        store
            .carry_forward_scope(lease, &first, 99_000, Some("carry"))
            .await?;
        store
            .create_sweep_manifest_with_plan(
                &third,
                &account(),
                &plan_for(&store, &third, &child_scope())?,
            )
            .await?;
        let lease = claim_current(&store, &third).await?;
        store
            .carry_forward_scope(lease, &second, 150_000, Some("carry"))
            .await?;
        let row: i64 = sqlx::query_scalar(
            "SELECT observed_at FROM inventory.scope_outcomes WHERE sweep_id=$1 AND scope_key=$2",
        )
        .bind(third.as_str())
        .bind(encode_scope(&child_scope())?)
        .fetch_one(&store.pool)
        .await?;
        assert_eq!(row, 42_000);
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn carry_after_lease_expiry_is_stale() -> TestResult {
        let (_db, store) = store().await?;
        let previous = SweepId::new("carry-exp-prev".to_owned())?;
        let current = SweepId::new("carry-exp-cur".to_owned())?;
        seed_previous(&store, &previous, 42_000).await?;
        store
            .create_sweep_manifest_with_plan(
                &current,
                &account(),
                &plan_for(&store, &current, &child_scope())?,
            )
            .await?;
        let scope = child_scope();
        let work = WorkSpec::new(current.clone(), scope, None, vec![1u8; 32])?;
        store.seed_works(&[work]).await?;
        let lease = store
            .claim(&current, 100_000, 60_000)
            .await?
            .expect("lease");
        let error = store
            .carry_forward_scope(lease, &previous, 99_000, Some("carry"))
            .await
            .expect_err("expired lease must be refused");
        assert!(matches!(error, StoreError::CarryStaleLease));
        Ok(())
    }
    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn carry_deleted_resource_is_refused() -> TestResult {
        let (_db, store) = store().await?;
        let previous = SweepId::new("carry-del-prev".to_owned())?;
        let current = SweepId::new("carry-del-cur".to_owned())?;
        seed_previous(&store, &previous, 42_000).await?;
        sqlx::query("DELETE FROM inventory.resources WHERE id='fn-1'")
            .execute(&store.pool)
            .await?;
        store
            .create_sweep_manifest_with_plan(
                &current,
                &account(),
                &plan_for(&store, &current, &child_scope())?,
            )
            .await?;
        let lease = claim_current(&store, &current).await?;
        let error = store
            .carry_forward_scope(lease, &previous, 99_000, Some("carry"))
            .await
            .expect_err("deleted resource must be refused");
        assert!(matches!(
            error,
            StoreError::Invalid("carried resource deleted since previous observation")
        ));
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn carry_unchanged_parent_reobserved_still_succeeds() -> TestResult {
        let (_db, store) = store().await?;
        let previous = SweepId::new("carry-unchanged-prev".to_owned())?;
        let current = SweepId::new("carry-unchanged-cur".to_owned())?;
        seed_previous(&store, &previous, 42_000).await?;
        store
            .create_sweep_manifest_with_plan(
                &current,
                &account(),
                &plan_for(&store, &current, &child_scope())?,
            )
            .await?;
        let lease = claim_current(&store, &current).await?;
        store
            .carry_forward_scope(lease, &previous, 99_000, Some("carry"))
            .await?;
        let row: i64 = sqlx::query_scalar(
            "SELECT observed_at FROM inventory.scope_outcomes WHERE sweep_id=$1 AND scope_key=$2",
        )
        .bind(current.as_str())
        .bind(encode_scope(&child_scope())?)
        .fetch_one(&store.pool)
        .await?;
        assert_eq!(row, 42_000);
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn carried_tag_keeps_old_observed_time() -> TestResult {
        let (_db, store) = store().await?;
        let previous = SweepId::new("carry-tag-prev".to_owned())?;
        let current = SweepId::new("carry-tag-cur".to_owned())?;
        seed_previous(&store, &previous, 42_000).await?;
        let encoded = encode_scope(&child_scope())?;
        let source = ownership_scope_bytes(&child_scope(), &vec![1u8; 32])?;
        sqlx::query("INSERT INTO inventory.tag_observations(account,region,kind,id,coverage,observed_at,last_complete_at,dedicated_sweep,dedicated_coverage,observation_scope,observation_sweep,selected_sweep,selected_observed_at) VALUES($1,$2,$3,$4,'complete',$5,$5,$6,'complete',$7,$8,$8,$5)")
            .bind(account().as_str()).bind("us-east-1").bind("AWS::Lambda::Function").bind("fn-1").bind(42_000).bind(previous.as_str()).bind(&source).bind(previous.as_str())
            .execute(&store.pool).await?;
        store
            .create_sweep_manifest_with_plan(
                &current,
                &account(),
                &plan_for(&store, &current, &child_scope())?,
            )
            .await?;
        let lease = claim_current(&store, &current).await?;
        store
            .carry_forward_scope(lease, &previous, 99_000, Some("carry"))
            .await?;
        let row: (i64, String) = sqlx::query_as("SELECT observed_at,selected_sweep FROM inventory.tag_observations WHERE observation_scope=$1 AND observation_sweep=$2").bind(&source).bind(previous.as_str()).fetch_one(&store.pool).await?;
        assert_eq!(row.0, 42_000);
        assert_eq!(row.1, current.as_str());
        Ok(())
    }
}
