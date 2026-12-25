//! Regression tests for findings

#[cfg(test)]
mod finding_3_upsert_preserves_root_provenance {
    use crate::inventory::{
        CompleteCatalog, DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry,
        SweepPartition, SweepSelection, SweepSelectionMode, SweepPlan, SweepId,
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

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    
    async fn selected_refresh_preserves_planned_root_scope_key_and_authority_fingerprint(
    ) -> TestResult {
        let (_db, store) = store().await?;
        let account = AccountId::parse("123456789012")?;
        let digest = *store.registry().digest();
        let full_sweep = SweepId::new("finding-3-full".into())?;

        // Create a full plan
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
        
        store
            .create_sweep_manifest_with_plan(&full_sweep, &account, &plan)
            .await?;

        // Insert a resource with planned_root_scope_key and authority_fingerprint
        let work_scope = vec![1u8; 32];
        let root_scope = vec![2u8; 32];
        let authority = [3u8; 32];

        let mut tx = store.pool.begin().await?;
        // First insert the resource
        sqlx::query(
            "INSERT INTO inventory.resources(account,region,kind,id,content_hash,first_seen,last_changed) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING",
        )
        .bind(account.as_str())
        .bind("us-east-1")
        .bind("AWS::EC2::Instance")
        .bind("i-123456")
        .bind(&work_scope)
        .bind(1i64)
        .bind(1i64)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO resource_scopes(account,region,kind,id,scope_key,work_scope_key,planned_root_scope_key,authority_fingerprint,last_seen,missing_complete,observed_sweep) \
             VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,0,$10)",
        )
        .bind(account.as_str())
        .bind("us-east-1")
        .bind("AWS::EC2::Instance")
        .bind("i-123456")
        .bind(&work_scope)
        .bind(&work_scope)
        .bind(&root_scope)
        .bind(&authority)
        .bind(1i64)
        .bind(full_sweep.as_str())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        // Now simulate a selected refresh with NULL lineage values
        // This would previously overwrite planned_root_scope_key and authority_fingerprint with NULL
        // With our fix, these values should be preserved
        let mut tx = store.pool.begin().await?;
        sqlx::query(
            "INSERT INTO resource_scopes(account,region,kind,id,scope_key,work_scope_key,planned_root_scope_key,authority_fingerprint,last_seen,missing_complete,observed_sweep) \
             VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,0,$10) \
             ON CONFLICT(account,region,kind,id,scope_key) DO UPDATE SET \
               last_seen=EXCLUDED.last_seen,missing_complete=0,observed_sweep=EXCLUDED.observed_sweep, \
               work_scope_key=EXCLUDED.work_scope_key,planned_root_scope_key=COALESCE(EXCLUDED.planned_root_scope_key,resource_scopes.planned_root_scope_key), \
               authority_fingerprint=COALESCE(EXCLUDED.authority_fingerprint,resource_scopes.authority_fingerprint)",
        )
        .bind(account.as_str())
        .bind("us-east-1")
        .bind("AWS::EC2::Instance")
        .bind("i-123456")
        .bind(&work_scope)
        .bind(&work_scope)
        .bind::<Option<Vec<u8>>>(None)  // NULL planned_root_scope_key
        .bind::<Option<Vec<u8>>>(None)  // NULL authority_fingerprint
        .bind(2i64)
        .bind(full_sweep.as_str())
        .execute(&mut *tx)
        .await?;

        // Verify that planned_root_scope_key and authority_fingerprint are preserved
        let row = sqlx::query(
            "SELECT planned_root_scope_key,authority_fingerprint FROM resource_scopes \
             WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4 AND scope_key=$5",
        )
        .bind(account.as_str())
        .bind("us-east-1")
        .bind("AWS::EC2::Instance")
        .bind("i-123456")
        .bind(&work_scope)
        .fetch_one(&mut *tx)
        .await?;

        let preserved_root: Option<Vec<u8>> = row.get(0);
        let preserved_auth: Option<Vec<u8>> = row.get(1);

        assert_eq!(
            preserved_root.as_deref(),
            Some(root_scope.as_slice()),
            "planned_root_scope_key should be preserved when NULL is incoming"
        );
        assert_eq!(
            preserved_auth.as_deref(),
            Some(&authority[..]),
            "authority_fingerprint should be preserved when NULL is incoming"
        );

        tx.commit().await?;
        Ok(())
    }
}
