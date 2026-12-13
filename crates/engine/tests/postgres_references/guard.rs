use super::*;
use inventory_engine::inventory::{ProjectionAck, StoreError};
use std::time::Instant;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn removing_the_last_reference_deletes_the_old_edge_and_republishes_its_target() -> TestResult
{
    run_with(reference_registry()?, remove_last).await
}

async fn remove_last(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    collect_target(store, "remove-target", B, &arn(B)).await?;
    let target_arn = arn(B);
    let mut source = page(
        store,
        "remove-source",
        A,
        vec![observation(A, "source", "before")?],
        &[&target_arn],
        false,
    )
    .await?;
    source.unresolved.push(reference(A, B, "references")?);
    let (result, kept) = store.commit_page_keeping(source, 60_000).await?;
    assert_eq!(result.stats.edges_changed, 1);
    assert_eq!(
        endpoints(pool).await?,
        [(B.to_owned(), "target".to_owned())]
    );
    for pending in store.drain_projection(10).await? {
        let key = pending.key.ok_or("unexpected full rebuild")?;
        assert_eq!(
            store
                .ack_projection(ProjectionAck::new(key, pending.revision)?)
                .await?,
            1
        );
    }

    // NULL authority: inert historical evidence; no capability is granted.
    let seeded = sqlx::query(
        "INSERT INTO inventory.reviewed_reference_evidence(proof,from_account,from_region,from_kind,from_id)
         SELECT decode(repeat('11',32),'hex'),account,region,kind,id FROM inventory.resources",
    ).execute(pool).await?.rows_affected();
    assert_eq!(seeded, 2);
    let update = PageCommit {
        lease: kept.ok_or("missing source continuation")?,
        observations: vec![observation(A, "source", "after")?],
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        children: Vec::new(),
        next_token: Some(b"second-page".to_vec()),
        continuation_digest: Some(Sha256::digest(b"second-page").into()),
        done: false,
        observed_at_ms: 102,
    };
    let result = store.commit_page(update).await?;
    assert_eq!(result.stats.resources_changed, 1);
    assert!(endpoints(pool).await?.is_empty());
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.unresolved_refs),\
        (SELECT count(*) FROM inventory.unresolved_ref_candidates)",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(counts, (0, 0));
    let evidence: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT from_account,from_region,from_id FROM inventory.reviewed_reference_evidence
         ORDER BY from_account,from_region,from_id",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(
        evidence,
        [(B.to_owned(), "us-east-1".to_owned(), "target".to_owned())]
    );

    let mut published = BTreeSet::new();
    for pending in store.drain_projection(10).await? {
        assert!(!pending.deleted && !pending.full_rebuild);
        published.insert(pending.key.ok_or("publication has no resource key")?);
    }
    assert_eq!(
        published,
        BTreeSet::from([key(A, "source")?, key(B, "target")?])
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; controlled reference-bearing performance probe"]
async fn reference_bearing_changed_page_probe() -> TestResult {
    run_with(reference_registry()?, measure_references).await
}

async fn measure_references(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    collect_target(store, "probe-target", B, &arn(B)).await?;
    let target_arn = arn(B);
    let mut lease = page(store, "probe-source", A, Vec::new(), &[&target_arn], false)
        .await?
        .lease;
    let mut samples = Vec::new();
    for token in 1_u8..=24 {
        let mut source = PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            children: Vec::new(),
            next_token: Some(vec![token]),
            continuation_digest: Some(Sha256::digest([token]).into()),
            done: false,
            observed_at_ms: i64::from(token).checked_add(101).ok_or("time overflow")?,
        };
        for index in 0..64 {
            let id = format!("source_{index:02}");
            source
                .observations
                .push(observation(A, &id, &format!("value_{token}"))?);
            let mut unresolved = reference(A, B, "references")?;
            unresolved.from = key(A, &id)?;
            source.unresolved.push(unresolved);
        }
        let start = Instant::now();
        let (result, kept) = store.commit_page_keeping(source, 60_000).await?;
        let elapsed = u64::try_from(start.elapsed().as_nanos())?;
        if token > 4 {
            assert_eq!(result.stats.resources_changed, 64);
            assert_eq!(result.stats.edges_changed, 0);
            samples.push(elapsed);
        }
        lease = kept.ok_or("missing reference continuation")?;
    }
    let actual: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.resources),\
        (SELECT count(*) FROM inventory.edges),\
        (SELECT count(*) FROM inventory.unresolved_refs)",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(actual, (65, 64, 64));
    println!("REFERENCE_BEARING_PROBE rows=64 warmup=3 samples=20 commit_ns={samples:?}");
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn projection_ack_batch_matches_each_key_to_its_exact_revision() -> TestResult {
    run_with(reference_registry()?, async |store, _, _| {
        collect_target(store, "ack-pair-a", A, "a").await?;
        collect_target(store, "ack-pair-b", B, "b").await?;
        let pending = store.drain_projection(10).await?;
        let [first, second] = pending.as_slice() else {
            return Err("expected two pending projections".into());
        };
        let first_key = first.key.clone().ok_or("unexpected rebuild marker")?;
        let second_key = second.key.clone().ok_or("unexpected rebuild marker")?;
        let swapped = [
            ProjectionAck::new(first_key.clone(), second.revision)?,
            ProjectionAck::new(second_key.clone(), first.revision)?,
        ];

        assert_eq!(store.ack_projection_batch(&swapped).await?, 0);
        assert_eq!(store.projection_state().await?.pending, 2);

        let exact = [
            ProjectionAck::new(first_key, first.revision)?,
            ProjectionAck::new(second_key, second.revision)?,
        ];
        assert_eq!(store.ack_projection_batch(&exact).await?, 2);
        assert_eq!(store.projection_state().await?.pending, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn projection_ack_batch_rejects_a_stale_revision_after_resource_update() -> TestResult {
    run_with(reference_registry()?, async |store, _, _| {
        collect_target(store, "ack-stale-before", A, "before").await?;
        let old = store
            .drain_projection(10)
            .await?
            .pop()
            .ok_or("initial projection absent")?;
        let key = old.key.clone().ok_or("unexpected rebuild marker")?;

        collect_target(store, "ack-stale-after", A, "after").await?;
        let current = store
            .drain_projection(10)
            .await?
            .pop()
            .ok_or("updated projection absent")?;
        assert!(current.revision > old.revision);
        assert_eq!(current.key.as_ref(), Some(&key));
        assert_eq!(
            store
                .ack_projection_batch(&[ProjectionAck::new(key, old.revision)?])
                .await?,
            0
        );
        let remains = store.drain_projection(10).await?;
        assert_eq!(remains, [current]);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn projection_ack_batch_replay_is_an_idempotent_zero_row_ack() -> TestResult {
    run_with(reference_registry()?, async |store, _, _| {
        collect_target(store, "ack-replay", A, "value").await?;
        let pending = store
            .drain_projection(10)
            .await?
            .pop()
            .ok_or("projection absent")?;
        let ack = ProjectionAck::new(
            pending.key.clone().ok_or("unexpected rebuild marker")?,
            pending.revision,
        )?;
        assert_eq!(
            store
                .ack_projection_batch(std::slice::from_ref(&ack))
                .await?,
            1
        );
        assert_eq!(store.ack_projection_batch(&[ack]).await?, 0);
        assert_eq!(store.projection_state().await?.pending, 0);
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn projection_ack_batch_rejects_rebuild_sentinel_atomically_and_preserves_marker()
-> TestResult {
    run_with(reference_registry()?, async |store, _, _| {
        collect_target(store, "ack-sentinel-a", A, "a").await?;
        collect_target(store, "ack-sentinel-b", B, "b").await?;
        let pending = store.drain_projection(10).await?;
        let [first, second] = pending.as_slice() else {
            return Err("expected two pending projections".into());
        };
        store.mark_projection_rebuild_required().await?;

        let resource_ack = ProjectionAck::new(
            first.key.clone().ok_or("unexpected rebuild marker")?,
            first.revision,
        )?;
        let invalid = [resource_ack, ProjectionAck::full_rebuild(second.revision)?];
        assert!(matches!(
            store.ack_projection_batch(&invalid).await,
            Err(StoreError::Invalid(_))
        ));
        let state = store.projection_state().await?;
        assert_eq!(state.pending, 2);
        assert!(state.rebuild_required);

        let exact = pending
            .iter()
            .map(|item| {
                Ok(ProjectionAck::new(
                    item.key.clone().ok_or("unexpected rebuild marker")?,
                    item.revision,
                )?)
            })
            .collect::<TestResult<Vec<_>>>()?;
        assert_eq!(store.ack_projection_batch(&exact).await?, 2);
        let state = store.projection_state().await?;
        assert_eq!(state.pending, 0);
        assert!(state.rebuild_required);
        Ok(())
    })
    .await
}
