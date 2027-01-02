use super::*;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_pending_parent_discovery_when_late_equivalent_positive_context_is_admitted_then_absence_waits_for_its_completion()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    single(SingleFixture { store: &store, catalog: &catalog, sweep: "initial", ordinal: 0, positive: true, at: 1 }).await?;
    let original_seen = first_seen(&pool).await?;
    single(SingleFixture { store: &store, catalog: &catalog, sweep: "missing-once", ordinal: 1, positive: false, at: 3 }).await?;
    let sweep = SweepId::new("late-discovery".to_owned())?;
    let root = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("ListPortals")?,
        None,
    )?;
    let host = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("eu-west-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("ListPortals")?,
        None,
    )?;
    let listing = || -> TestResult<Vec<u8>> {
        Ok(Record::encode(&Value::Map(BTreeMap::new()))?.into_bytes())
    };
    crate::test_store::seed_planned(
        &store,
        &[
            WorkSpec::new(sweep.clone(), root, None, listing()?)?,
            WorkSpec::new(sweep.clone(), host.clone(), None, listing()?)?,
        ],
    )
    .await?;
    let mut discovery = None;
    let mut hosted = None;
    for _ in 0..2 {
        let lease = store
            .claim(&sweep, 5, 10_000)
            .await?
            .ok_or("planned listing lease absent")?;
        if lease.scope() == &host {
            hosted = Some(lease);
        } else {
            discovery = Some(lease);
        }
    }
    let (inner_discovery, inner_hosted) = discovery
        .zip(hosted)
        .ok_or("planned listings not both leased")?;
    page(
        &store,
        inner_hosted,
        Vec::new(),
        vec![contextual_work(&sweep, 2, None)?],
        5,
    )
    .await?;
    let empty = store
        .claim(&sweep, 5, 10_000)
        .await?
        .ok_or("hosted context lease absent")?;
    page(&store, empty, Vec::new(), Vec::new(), 6).await?;
    assert!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .is_some(),
        "resource deleted before discovery"
    );
    assert_eq!(first_seen(&pool).await?, original_seen);
    page(
        &store,
        inner_discovery,
        vec![portal_observation(
            &catalog,
            "ListPortals",
            PORTAL,
            "stable",
        )?],
        vec![contextual_work(&sweep, 3, None)?],
        7,
    )
    .await?;
    let late = store
        .claim(&sweep, 8, 10_000)
        .await?
        .ok_or("late positive context absent")?;
    page(
        &store,
        late,
        vec![portal_observation(&catalog, "GetPortal", PORTAL, "stable")?],
        Vec::new(),
        9,
    )
    .await?;
    assert!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .is_some(),
        "late positive lost"
    );
    assert_eq!(first_seen(&pool).await?, original_seen);
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_equivalent_contexts_when_empty_and_positive_complete_in_either_order_then_no_transient_tombstone_or_first_seen_reset()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    for positive_first in [false, true] {
        let (database, store, pool) = store_with_reader(&catalog).await?;
        single(SingleFixture { store: &store, catalog: &catalog, sweep: "initial", ordinal: 0, positive: true, at: 1 }).await?;
        let original = crate::test_store::projection_resource(&store, &key()?)
            .await?
            .ok_or("initial resource absent")?;
        let original_seen = first_seen(&pool).await?;
        single(SingleFixture { store: &store, catalog: &catalog, sweep: "missing-once", ordinal: 1, positive: false, at: 3 }).await?;
        assert_eq!(ownership(&pool).await?, (1, 1));
        let (first, second) = pair(&store, "duplicate-positive", 2, 5).await?;
        let observations = if positive_first {
            vec![portal_observation(&catalog, "GetPortal", PORTAL, "stable")?]
        } else {
            Vec::new()
        };
        page(&store, first, observations, Vec::new(), 6).await?;
        assert_eq!(
            crate::test_store::projection_resource(&store, &key()?)
                .await?
                .ok_or("positive resource absent")?,
            original
        );
        assert_eq!(first_seen(&pool).await?, original_seen);
        let next_observations = if positive_first {
            Vec::new()
        } else {
            vec![portal_observation(&catalog, "GetPortal", PORTAL, "stable")?]
        };
        page(&store, second, next_observations, Vec::new(), 7).await?;
        assert_eq!(
            crate::test_store::projection_resource(&store, &key()?)
                .await?
                .ok_or("positive resource absent")?,
            original
        );
        assert_eq!(first_seen(&pool).await?, original_seen);
        assert_eq!(ownership(&pool).await?, (1, 0));
        let (resolved_first, resolved_second) = pair(&store, "duplicate-missing-one", 4, 8).await?;
        page(&store, resolved_first, Vec::new(), Vec::new(), 9).await?;
        assert_eq!(ownership(&pool).await?, (1, 0));
        page(&store, resolved_second, Vec::new(), Vec::new(), 10).await?;
        assert_eq!(ownership(&pool).await?, (1, 1));
        let (owner_resolved, owned_store) = pair(&store, "duplicate-missing-two", 6, 11).await?;
        page(&store, owner_resolved, Vec::new(), Vec::new(), 12).await?;
        assert!(
            crate::test_store::projection_resource(&store, &key()?)
                .await?
                .is_some()
        );
        page(&store, owned_store, Vec::new(), Vec::new(), 13).await?;
        assert!(
            crate::test_store::projection_resource(&store, &key()?)
                .await?
                .is_none(),
            "retired equivalent authority kept its resource"
        );
        store.close().await;
        pool.close().await;
        database.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_equivalent_partial_and_complete_executions_when_sweep_drains_then_partial_blocks_negative_authority()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    single(SingleFixture { store: &store, catalog: &catalog, sweep: "initial", ordinal: 0, positive: true, at: 1 }).await?;
    single(SingleFixture { store: &store, catalog: &catalog, sweep: "missing-once", ordinal: 1, positive: false, at: 3 }).await?;
    let (complete, partial) = pair(&store, "partial-and-complete", 2, 5).await?;
    page(&store, complete, Vec::new(), Vec::new(), 6).await?;
    store
        .finish_scope(partial, ScopeOutcome::Partial, 7, None)
        .await?;
    assert!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .is_some(),
        "partial completion must preserve the resource"
    );
    assert_eq!(ownership(&pool).await?, (1, 1));
    single(SingleFixture { store: &store, catalog: &catalog, sweep: "actual-second-miss", ordinal: 4, positive: false, at: 8 }).await?;
    assert!(
        crate::test_store::projection_resource(&store, &key()?)
            .await?
            .is_none(),
        "the second complete miss must retire the resource"
    );
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}
