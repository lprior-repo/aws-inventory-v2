use super::{TestResult, pages};
use crate::inventory::{
    FleetOwner, InventoryStore, ProjectionAck, ProjectionIdentity, ProjectionStore, StoreError,
};
use inventory_core::record::Exclusions;
use std::time::Duration;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn rollback_and_retry_both_statement_and_deferred_commit_aborts() -> TestResult {
    pages::run(async |store, pool, _| {
        let lease = pages::seed(store, "abort-retry").await?;
        sqlx::raw_sql(
            "CREATE SEQUENCE inventory.attempt;
             CREATE FUNCTION inventory.abort_write() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN
               IF nextval('inventory.attempt')=1 THEN RAISE deadlock_detected; END IF;
               RETURN NEW;
             END $$;
             CREATE FUNCTION inventory.abort_commit() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN
               IF currval('inventory.attempt')=2 THEN RAISE serialization_failure; END IF;
               RETURN NEW;
             END $$;
             CREATE TRIGGER abort_write BEFORE UPDATE ON inventory.work_queue
                FOR EACH ROW EXECUTE FUNCTION inventory.abort_write();
             CREATE CONSTRAINT TRIGGER abort_commit AFTER UPDATE ON inventory.work_queue
                DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION inventory.abort_commit();",
        ).execute(pool).await?;
        store.commit_page(pages::page(lease, Vec::new(), 1, 2)).await?;
        let row: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT last_value FROM inventory.attempt),
                    (SELECT count(*) FROM inventory.work_tokens),
                    (SELECT count(*) FROM inventory.scope_outcomes)",
        ).fetch_one(pool).await?;
        assert_eq!(row, (3, 1, 0));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn validated_lineage_and_missing_lineage_are_stored_as_pairs() -> TestResult {
    pages::run(async |store, pool, _| {
        let lease = pages::planned_seed(store, "members").await?;
        let mut child = pages::work("members", Some(pages::key("parent")?))?;
        child.mark_scope_member(pages::key("first")?.id);
        let mut page = pages::page(lease, Vec::new(), 1, 2);
        page.children.push(child);
        store.commit_page(page).await?;
        let resolved_lease = pages::claim(store, "members", 3).await?;
        sqlx::query("UPDATE inventory.work_queue SET planned_root_scope_key=NULL WHERE state=1")
            .execute(pool)
            .await?;
        let mut resolved_child = pages::work("members", Some(pages::key("second")?))?;
        resolved_child.mark_scope_member(pages::key("second")?.id);
        let mut next_page = pages::page(resolved_lease, Vec::new(), 2, 4);
        next_page.children.push(resolved_child);
        store.commit_page(next_page).await?;
        let rows: Vec<(String, bool, bool)> = sqlx::query_as(
            "SELECT member_id,planned_root_scope_key IS NOT NULL,authority_fingerprint IS NOT NULL
             FROM inventory.scope_members ORDER BY member_id",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(
            rows,
            [
                ("first".to_owned(), true, true),
                ("second".to_owned(), false, false)
            ]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn identical_insert_conflict_keeps_scope_lineage_and_parent() -> TestResult {
    pages::run(async |store, pool, _| {
        let parent = pages::key("parent")?;
        let work = pages::work("conflict", Some(parent))?;
        store.seed_works(&[work]).await?;
        let lease = pages::claim(store, "conflict", 1).await?;
        let observation = pages::observation("child", [], Exclusions::none())?;
        let page = pages::page(lease, vec![observation], 1, 2);
        let context = super::super::Context::new(&store.registry, &page, &[])?;
        let mut tx = store.pool.begin().await?;
        let mut states = super::super::resources::states(&page);
        super::super::resources::load(&mut tx, &mut states, &context).await?;
        let grants = super::super::apply(&context, &mut states)?;
        assert!(grants.is_empty());
        let state = states.values_mut().next().ok_or("missing child state")?;
        super::super::resources::prepare(state, page.observed_at_ms)?;
        let prepared = state.prepared.as_ref().ok_or("missing prepared observation")?;
        assert!(prepared.new);
        sqlx::query(
            "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed)
             VALUES ('123456789012','us-east-1','AWS::Example::Kind0','parent',NULL,'',0,0),
                    ('123456789012','us-east-1','AWS::Example::Kind0','child',$1,$2,0,0)"
        ).bind(prepared.aggregate.observation.name()).bind(prepared.hash.as_slice()).execute(pool).await?;
        sqlx::query(
            "INSERT INTO inventory.resource_scopes(account,region,kind,id,scope_key,planned_root_scope_key,
                authority_fingerprint,last_seen,observed_sweep)
             VALUES('123456789012','us-east-1','AWS::Example::Kind0','child',$1,'root',repeat('a',32)::bytea,0,'earlier')"
        ).bind(context.identity.source.as_ref()).execute(pool).await?;
        super::super::resource_write::persist(&mut tx, &states, &page, &context.identity.source, 256).await?;
        tx.commit().await?;
        let result: (String, Vec<u8>, Vec<u8>, String) = sqlx::query_as(
            "SELECT observed_sweep,planned_root_scope_key,authority_fingerprint,parent_id
             FROM inventory.resource_scopes s JOIN inventory.resource_parents p
             ON p.child_id=s.id AND p.scope_key=s.scope_key WHERE s.id='child'"
        ).fetch_one(pool).await?;
        assert_eq!(result, ("conflict".to_owned(), b"root".to_vec(), vec![b'a';32], "parent".to_owned()));
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn fleet_rejects_unowned_renew_and_release_before_mutation() -> TestResult {
    pages::run(async |store, _, _| {
        let account = pages::key("owner")?.account;
        let owner = FleetOwner::parse("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa")?;
        let guard = store
            .claim_fleet(&account, &owner, &[1; 32], 60_000)
            .await?
            .ok_or("missing coordinator")?;
        let lease = pages::seed(store, "foreign").await?;
        let fleet = store.fleet_store(&guard);
        assert!(matches!(
            fleet.renew_lease(&lease, 60_000).await,
            Err(StoreError::FleetLeaseLost)
        ));
        assert!(matches!(
            fleet.release_lease(lease.clone()).await,
            Err(StoreError::FleetLeaseLost)
        ));
        store.release_lease(lease).await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn metadata_waits_for_revision_lock_and_invalid_ack_fails_first() -> TestResult {
    pages::run(async |store, pool, _| {
        let mut blocker = pool.begin().await?;
        crate::inventory::postgres::outbox::lock_revision(&mut blocker).await?;
        let identity = ProjectionIdentity {
            endpoint: "redis://localhost".into(),
            graph: "test".into(),
        };
        let ack = ProjectionAck {
            key: None,
            revision: 0,
        };
        assert!(matches!(
            tokio::time::timeout(Duration::from_secs(1), store.ack_projection(ack)).await?,
            Err(StoreError::Invalid("projection revision must be positive"))
        ));
        let mark = store.mark_projection_rebuild_required();
        let write = store.write_projection_identity(&identity);
        tokio::pin!(mark, write);
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut mark)
                .await
                .is_err()
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut write)
                .await
                .is_err()
        );
        blocker.rollback().await?;
        tokio::try_join!(mark, write)?;
        assert!(store.projection_state().await?.rebuild_required);
        assert_eq!(
            store.read_projection_identity().await?.as_ref(),
            Some(&identity)
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn competing_opens_repair_missing_bounds_columns_and_index() -> TestResult {
    pages::run(async |store, pool, _| {
        sqlx::raw_sql(
            "ALTER TABLE inventory.work_queue
                DROP CONSTRAINT work_queue_admitted_by_scope_check,
                DROP CONSTRAINT work_queue_planned_root_scope_key_check,
                DROP COLUMN authority_key;
             ALTER TABLE inventory.tag_observations DROP COLUMN selected_source;
             ALTER TABLE inventory.resource_scopes DROP COLUMN work_scope_key;
             DROP INDEX inventory.resource_scopes_observed_sweep;"
        ).execute(pool).await?;
        use crate::inventory::postgres::schema::ensure_extensions;
        tokio::try_join!(ensure_extensions(&store.pool), ensure_extensions(&store.pool))?;
        let lease = pages::seed(store, "bounds").await?;
        for statement in [
            "UPDATE inventory.work_queue SET admitted_by_scope=repeat('x',16385)::bytea",
            "UPDATE inventory.work_queue SET planned_root_scope_key=repeat('x',16385)::bytea",
        ] {
            let error = sqlx::query(statement).execute(pool).await.err().ok_or("oversized queue key was accepted")?;
            assert_eq!(error.as_database_error().and_then(|e| e.code()).as_deref(), Some("23514"));
        }
        let index: bool = sqlx::query_scalar("SELECT indisvalid FROM pg_index WHERE indexrelid='inventory.resource_scopes_observed_sweep'::regclass").fetch_one(pool).await?;
        assert!(index);
        store.release_lease(lease).await?;
        Ok(())
    }).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn stale_positive_authority_generation_blocks_completion() -> TestResult {
    pages::run(async |store, pool, _| {
        let roots = [
            pages::work("stale", Some(pages::key("first")?))?,
            pages::work("stale", Some(pages::key("second")?))?,
        ];
        pages::create_planned_manifest(store, &roots).await?;
        store.seed_works(&roots).await?;
        let first = pages::claim(store, "stale", 1).await?;
        let second = pages::claim(store, "stale", 1).await?;
        store
            .commit_page(pages::terminal_page(first, Vec::new(), 2))
            .await?;
        sqlx::query("UPDATE inventory.work_queue SET authority_generation=0 WHERE state=2")
            .execute(pool)
            .await?;
        store
            .commit_page(pages::terminal_page(second, Vec::new(), 3))
            .await?;
        let fresh: i64 =
            sqlx::query_scalar("SELECT completed FROM inventory.sweeps WHERE sweep_id='stale'")
                .fetch_one(pool)
                .await?;
        assert_eq!(fresh, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn a_later_rebuild_request_or_target_change_invalidates_an_inflight_ack() -> TestResult {
    pages::run(async |store, _, _| {
        let current = ProjectionIdentity {
            endpoint: "redis://localhost".into(),
            graph: "new".into(),
        };
        let stale = ProjectionIdentity {
            endpoint: "redis://localhost".into(),
            graph: "old".into(),
        };
        store.request_graph_rebuild().await?;
        let [first] = &store.drain_projection(1).await?[..] else {
            return Err("missing rebuild".into());
        };
        store.mark_projection_rebuild_required().await?;
        assert_eq!(
            store.ack_projection_rebuild(first.revision, &stale).await?,
            0
        );
        let [second] = &store.drain_projection(1).await?[..] else {
            return Err("missing rebuild".into());
        };
        store.write_projection_identity(&current).await?;
        assert_eq!(
            store
                .ack_projection_rebuild(second.revision, &stale)
                .await?,
            0
        );
        assert_eq!(store.read_projection_identity().await?, Some(current));
        assert!(store.projection_state().await?.rebuild_required);
        Ok(())
    })
    .await
}
