use super::*;
use inventory_core::inventory::{Region, ResourceKey, Tag, TagCoverage, TagObservation};
use inventory_engine::inventory::{
    BatchCommit, ChangeStats, InventoryStore, PendingProjection, WorkLease,
};

type QueueAuthority = (i64, i64, i64, i64, Vec<u8>, Vec<u8>);

async fn pending_for(store: &PgStore, resource: &ResourceKey) -> TestResult<PendingProjection> {
    store
        .drain_projection(10)
        .await?
        .into_iter()
        .find(|entry| entry.key.as_ref() == Some(resource))
        .ok_or_else(|| "resource projection absent".into())
}

async fn empty(store: &PgStore, sweep: &str, account: &str) -> TestResult<BatchCommit> {
    Ok(BatchCommit {
        page: page(store, sweep, account, Vec::new(), &[], true).await?,
        keep_ms: None,
    })
}

async fn authority(pool: &PgPool, sweep: &str) -> TestResult<QueueAuthority> {
    Ok(sqlx::query_as(
        "SELECT generation,authority_generation,authority_complete,last_complete,bindings,context \
         FROM inventory.work_queue WHERE sweep_id=$1",
    )
    .bind(sweep)
    .fetch_one(pool)
    .await?)
}

fn regional(
    sweep: &str,
    account: &str,
    region: &str,
    token: Option<Vec<u8>>,
) -> TestResult<WorkSpec> {
    let base = support::scope(region)?;
    Ok(WorkSpec::new(
        SweepId::new(sweep.into())?,
        ScopeKey::new(
            AccountId::parse(account)?,
            Region::parse(region)?,
            base.service().clone(),
            base.operation().clone(),
            None,
        )?,
        token,
        Vec::new(),
    )?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn final_empty_batch_preserves_incoming_cursor_history_and_exact_authority() -> TestResult {
    run(async |store, pool, _| {
        let first = page(
            store,
            "empty-tail-a",
            A,
            vec![observation(A, "prefix-seen", "value")?],
            &[],
            false,
        )
        .await?;
        let cursor = first.next_token.clone().ok_or("first cursor absent")?;
        store.commit_page(first).await?;
        let tail = claim(store, "empty-tail-a", 102).await?;
        assert_eq!(tail.token(), Some(cursor.as_slice()));
        let before = authority(pool, "empty-tail-a").await?;
        let tokens: Vec<Vec<u8>> = sqlx::query_scalar(
            "SELECT digest FROM inventory.work_tokens WHERE sweep_id='empty-tail-a' ORDER BY digest",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(tokens.len(), 1);
        let batch = [
            empty(store, "empty-tail-b", B).await?,
            BatchCommit {
                page: support::page(tail, Vec::new(), true, None, 103),
                keep_ms: Some(i64::MAX),
            },
        ];
        let results = store.commit_batch(&batch).await?;
        assert_eq!(results.len(), 2);
        for (result, kept) in results {
            assert_eq!(result.stats, ChangeStats::default());
            assert_eq!(result.next_generation, None);
            assert!(!result.repeated_token);
            assert!(kept.is_none());
        }
        assert_eq!(authority(pool, "empty-tail-a").await?, before);
        let after: Vec<Vec<u8>> = sqlx::query_scalar(
            "SELECT digest FROM inventory.work_tokens WHERE sweep_id='empty-tail-a' ORDER BY digest",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(after, tokens);
        let queue: (i64, Option<Vec<u8>>, i64) = sqlx::query_as(
            "SELECT state,token,lease_until FROM inventory.work_queue WHERE sweep_id='empty-tail-a'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(queue, (2, None, 0));
        let outcomes: Vec<(String, String, i64, Option<String>)> = sqlx::query_as(
            "SELECT sweep_id,outcome,observed_at,detail FROM inventory.scope_outcomes ORDER BY sweep_id",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(
            outcomes,
            [
                ("empty-tail-a".into(), "complete".into(), 103, None),
                ("empty-tail-b".into(), "complete".into(), 101, None)
            ]
        );
        let seen: (i64, String) = sqlx::query_as(
            "SELECT missing_complete,observed_sweep FROM inventory.resource_scopes WHERE account=$1 AND id='prefix-seen'",
        )
        .bind(A)
        .fetch_one(pool)
        .await?;
        assert_eq!(seen, (0, "empty-tail-a".into()));
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn terminal_empty_batch_does_not_promote_an_incomplete_prefix_to_absence_authority()
-> TestResult {
    run(async |store, pool, _| {
        let initial = page(
            store,
            "prefix-baseline",
            A,
            vec![observation(A, "protected", "value")?],
            &[],
            true,
        )
        .await?;
        store.commit_page(initial).await?;
        let first_miss = empty(store, "prefix-first-miss", A).await?;
        store.commit_batch(std::slice::from_ref(&first_miss)).await?;
        let before: (i64, String, i64) = sqlx::query_as(
            "SELECT missing_complete,completed_sweep,last_seen FROM inventory.resource_scopes WHERE account=$1 AND id='protected'",
        )
        .bind(A)
        .fetch_one(pool)
        .await?;
        assert_eq!(before, (1, "prefix-first-miss".into(), 101));
        let sweep = SweepId::new("prefix-unknown-head".into())?;
        store.create_sweep_manifest(&sweep, A).await?;
        let cursor = b"preexisting-unobserved-prefix".to_vec();
        store
            .seed_works(&[regional(
                sweep.as_str(),
                A,
                "us-east-1",
                Some(cursor.clone()),
            )?])
            .await?;
        let tail = claim(store, sweep.as_str(), 200).await?;
        assert_eq!(tail.token(), Some(cursor.as_slice()));
        assert_eq!(authority(pool, sweep.as_str()).await?.2, 0);
        let batch = [
            BatchCommit {
                page: support::page(tail, Vec::new(), true, None, 201),
                keep_ms: None,
            },
            empty(store, "prefix-companion", B).await?,
        ];
        for (result, kept) in store.commit_batch(&batch).await? {
            assert_eq!(result.stats.resources_deleted, 0);
            assert!(kept.is_none());
        }
        assert_eq!(authority(pool, sweep.as_str()).await?.2, 0);
        let after: (i64, String, i64) = sqlx::query_as(
            "SELECT missing_complete,completed_sweep,last_seen FROM inventory.resource_scopes WHERE account=$1 AND id='protected'",
        )
        .bind(A)
        .fetch_one(pool)
        .await?;
        assert_eq!(after, before);
        let fresh = [
            empty(store, "prefix-fresh-full", A).await?,
            empty(store, "prefix-fresh-companion", B).await?,
        ];
        let results = store.commit_batch(&fresh).await?;
        assert_eq!(
            results.first().ok_or("fresh result absent")?.0.stats.resources_deleted,
            1
        );
        let remaining: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.resources WHERE account=$1 AND id='protected'",
        )
        .bind(A)
        .fetch_one(pool)
        .await?;
        assert_eq!(remaining, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn zero_pair_complete_tag_observation_is_not_an_empty_page_and_clears_tags() -> TestResult {
    run(async |store, pool, _| {
        let mut initial = page(
            store,
            "tag-baseline",
            A,
            vec![observation(A, "tagged", "value")?],
            &[],
            true,
        )
        .await?;
        initial.tags.push(TagObservation::new(
            key(A, "tagged")?,
            TagCoverage::Complete,
            vec![Tag::new("owner", "old")?],
        )?);
        store.commit_page(initial).await?;
        let target = key(A, "tagged")?;
        let before = pending_for(store, &target).await?;
        assert!(!before.deleted);
        let mut clearing = empty(store, "tag-clear", A).await?;
        clearing.page.tags.push(TagObservation::new(
            key(A, "tagged")?,
            TagCoverage::Complete,
            Vec::new(),
        )?);
        store
            .commit_batch(&[empty(store, "tag-companion", B).await?, clearing])
            .await?;
        let counts: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM inventory.tags WHERE account=$1 AND id='tagged'),\
             (SELECT count(*) FROM inventory.resources WHERE account=$1 AND id='tagged')",
        )
        .bind(A)
        .fetch_one(pool)
        .await?;
        assert_eq!(counts, (0, 1));
        let coverage: (String, i64, i64) = sqlx::query_as(
            "SELECT coverage,observed_at,last_complete_at FROM inventory.tag_observations WHERE account=$1 AND id='tagged'",
        )
        .bind(A)
        .fetch_one(pool)
        .await?;
        assert_eq!(coverage, ("complete".into(), 101, 101));
        let projection = pending_for(store, &target).await?;
        assert!(projection.revision > before.revision);
        assert!(!projection.deleted);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn child_admission_preserves_membership_until_two_later_empty_batch_misses() -> TestResult {
    run(async |store, pool, _| {
        let mut parent = empty(store, "member-parent", A).await?;
        let root = parent.page.lease.scope();
        let mut child = WorkSpec::new(
            parent.page.lease.sweep().clone(),
            ScopeKey::new(
                root.account().clone(),
                root.region().clone(),
                root.service().clone(),
                root.operation().clone(),
                Some(key(A, "member")?),
            )?,
            None,
            Vec::new(),
        )?;
        child.mark_scope_member(ResourceId::parse("listed-member")?);
        parent.page.children.push(child);
        store
            .commit_batch(&[parent, empty(store, "member-companion", B).await?])
            .await?;
        let states: Vec<i64> = sqlx::query_scalar(
            "SELECT state FROM inventory.work_queue WHERE sweep_id='member-parent' ORDER BY scope_key",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(states, [2, 0]);
        let member: (String, i64, String) = sqlx::query_as(
            "SELECT member_id,missing_complete,observed_sweep FROM inventory.scope_members WHERE account=$1",
        )
        .bind(A)
        .fetch_one(pool)
        .await?;
        assert_eq!(member, ("listed-member".into(), 0, "member-parent".into()));
        let sweep = SweepId::new("member-parent".into())?;
        assert_eq!(store.sweep_summary(&sweep).await?.work_pending, 1);
        let completed: i64 = sqlx::query_scalar(
            "SELECT completed FROM inventory.sweeps WHERE sweep_id='member-parent'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(completed, 0);
        let lease = claim(store, sweep.as_str(), 102).await?;
        assert!(lease.scope().parent().is_some());
        store
            .commit_page(support::page(
                lease,
                vec![observation(A, "member", "value")?],
                true,
                None,
                103,
            ))
            .await?;
        for (sweep, expected_deleted, expected_members) in [
            ("member-miss-one", 0, 1),
            ("member-miss-two", 1, 0),
        ] {
            let companion = format!("{sweep}-companion");
            let batch = [
                empty(store, &companion, B).await?,
                empty(store, sweep, A).await?,
            ];
            let results = store.commit_batch(&batch).await?;
            assert_eq!(
                results.last().ok_or("member result absent")?.0.stats.resources_deleted,
                expected_deleted
            );
            let count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM inventory.scope_members WHERE account=$1",
            )
            .bind(A)
            .fetch_one(pool)
            .await?;
            assert_eq!(count, expected_members);
            let remaining: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM inventory.resources WHERE account=$1 AND id='member'",
            )
            .bind(A)
            .fetch_one(pool)
            .await?;
            assert_eq!(remaining, expected_members);
        }
        Ok(())
    })
    .await
}

async fn seed_pair(store: &PgStore, sweep: &str, account: &str) -> TestResult<Vec<WorkLease>> {
    let id = SweepId::new(sweep.into())?;
    store.create_sweep_manifest(&id, account).await?;
    store
        .seed_works(&[
            regional(sweep, account, "us-east-1", None)?,
            regional(sweep, account, "us-west-2", None)?,
        ])
        .await?;
    Ok(store.claim_batch(&id, 100, 10_000, 2).await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn interleaved_empty_sweeps_attribute_deletions_to_each_sweeps_last_input() -> TestResult {
    run(async |store, pool, _| {
        for (account, sweep, ids) in [
            (A, "multi-seed-a", vec!["old-a"]),
            (B, "multi-seed-b", vec!["old-b-one", "old-b-two"]),
        ] {
            let rows = ids
                .into_iter()
                .map(|id| observation(account, id, id))
                .collect::<TestResult<Vec<_>>>()?;
            store
                .commit_page(page(store, sweep, account, rows, &[], true).await?)
                .await?;
        }
        let first_misses = [
            empty(store, "multi-first-a", A).await?,
            empty(store, "multi-first-b", B).await?,
        ];
        for (result, _) in store.commit_batch(&first_misses).await? {
            assert_eq!(result.stats.resources_deleted, 0);
        }
        let [a_east, a_west]: [WorkLease; 2] = seed_pair(store, "multi-final-a", A)
            .await?
            .try_into()
            .map_err(|_| "two A leases absent")?;
        let [b_east, b_west]: [WorkLease; 2] = seed_pair(store, "multi-final-b", B)
            .await?
            .try_into()
            .map_err(|_| "two B leases absent")?;
        let batch: Vec<_> = [(b_west, 105), (a_east, 106), (b_east, 107), (a_west, 108)]
            .into_iter()
            .map(|(lease, at)| BatchCommit {
                page: support::page(lease, Vec::new(), true, None, at),
                keep_ms: None,
            })
            .collect();
        let results = store.commit_batch(&batch).await?;
        assert_eq!(results.len(), 4);
        let deleted: Vec<_> = results
            .iter()
            .map(|(result, _)| result.stats.resources_deleted)
            .collect();
        assert_eq!(deleted, [0, 0, 2, 1]);
        let sweeps: Vec<(String, i64, i64)> = sqlx::query_as(
            "SELECT sweep_id,completed,ended_at FROM inventory.sweeps \
             WHERE sweep_id IN('multi-final-a','multi-final-b') ORDER BY sweep_id",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(
            sweeps,
            [
                ("multi-final-a".into(), 1, 108),
                ("multi-final-b".into(), 1, 107)
            ]
        );
        let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources")
            .fetch_one(pool)
            .await?;
        assert_eq!(remaining, 0);
        let mut tombstones = Vec::new();
        for entry in store.drain_projection(10).await? {
            assert!(entry.deleted);
            assert!(!entry.full_rebuild);
            tombstones.push(entry.key.ok_or("tombstone key absent")?);
        }
        tombstones.sort();
        let mut expected = vec![key(A, "old-a")?, key(B, "old-b-one")?, key(B, "old-b-two")?];
        expected.sort();
        assert_eq!(tombstones, expected);
        Ok(())
    })
    .await
}
