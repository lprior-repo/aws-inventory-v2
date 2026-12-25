//! Regression tests for findings

#[cfg(test)]
mod finding_5_terminal_history_freezes_root_membership {
    use crate::inventory::{
        CompleteCatalog, DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry,
        SweepPartition, SweepSelection, SweepSelectionMode, SweepPlan, SweepId, WorkSpec,
    };
    use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
    use inventory_harness::postgres::{TestDatabase, admin_url};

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

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    
    async fn terminal_retained_history_rejects_new_roots_but_allows_identical_retries(
    ) -> TestResult {
        let (_db, store) = store().await?;
        let account = AccountId::parse("123456789012")?;
        let digest = *store.registry().digest();
        let sweep = SweepId::new("finding-5-terminal".into())?;

        // Create a full plan with a specific root
        let root = ScopeKey::new(
            account.clone(),
            Region::parse("us-east-1")?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            None,
        )?;
        let selection = SweepSelection::from_dimensions(
            SweepSelectionMode::Full,
            account.clone(),
            SweepPartition::Aws,
            Vec::new(),
            &[],
        )?;
        let plan = SweepPlan::new(selection, digest, [&root])?;

        // Create the sweep manifest
        store
            .create_sweep_manifest_with_plan(&sweep, &account, &plan)
            .await?;

        // Create a work spec for the initial root
        let work = WorkSpec::new(sweep.clone(), root.clone(), None, vec![9])?;

        // Seed initial work
        store.seed_works(&[work.clone()]).await?;

        // Verify work was added
        let mut tx = store.pool.begin().await?;
        let work_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM inventory.work_queue WHERE sweep_id=$1",
        )
        .bind(sweep.as_str())
        .fetch_one(&mut *tx)
        .await?;
        assert_eq!(work_count, 1, "initial work should be seeded");

        // Now mark the retained history as terminal
        // First insert a retained_sweeps entry and mark it as terminal
        sqlx::query(
            "INSERT INTO inventory.retained_sweeps(sweep_id,account,partition,sequence,plan_version,selection_mode,catalog_digest,authority_fingerprint,plan_complete,planned_count,selected_accounts,selected_regions,selected_services,selected_operations,status,terminalized,terminal_at) \
             VALUES($1,$2,'aws',1,1,'full',$3,$4,true,1,'{}','{}','{}','{}','failed',true,100) \
             ON CONFLICT(sweep_id) DO UPDATE SET status='failed',terminalized=true,terminal_at=100",
        )
        .bind(sweep.as_str())
        .bind(account.as_str())
        .bind(&digest)
        .bind(&[0u8; 32])
        .execute(&mut *tx)
        .await?;

        // Also add the expected root to retained_sweep_roots
        sqlx::query(
            "INSERT INTO inventory.retained_sweep_roots(sweep_id,root_scope_key,queue_present,terminal,outcome) \
             VALUES($1,$2,true,true,'complete') \
             ON CONFLICT DO NOTHING",
        )
        .bind(sweep.as_str())
        .bind(crate::inventory::work::ownership_scope_bytes(&root, &[])?)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        // Now try to seed an identical root - this should succeed (identical retry)
        let result = store.seed_works(&[work.clone()]).await;
        assert!(result.is_ok(), "identical retry should succeed: {:?}", result);

        // Try to seed a new distinct root - this should fail
        let new_root = ScopeKey::new(
            account.clone(),
            Region::parse("us-west-1")?,  // Different region
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeInstances")?,
            None,
        )?;
        let new_work = WorkSpec::new(sweep.clone(), new_root, None, vec![9])?;
        let result = store.seed_works(&[new_work]).await;
        assert!(
            result.is_err(),
            "new distinct root should be rejected when retained history is terminal"
        );

        Ok(())
    }
}
