use super::*;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_pending_parent_discovery_when_late_equivalent_positive_context_is_admitted_then_absence_waits_for_its_completion()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    single(&store, &catalog, "initial", 0, true, 1).await?;
    let original_seen = first_seen(&pool).await?;
    single(&store, &catalog, "missing-once", 1, false, 3).await?;
    let sweep = SweepId::new("late-discovery".to_owned())?;
    let root = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("ListPortals")?,
        None,
    )?;
    // A second planned listing hosts the empty context so both executions stay pending
    // under complete roots while the positive discovery runs from the first.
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
    let (discovery, hosted) = discovery
        .zip(hosted)
        .ok_or("planned listings not both leased")?;
    page(
        &store,
        hosted,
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
        discovery,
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
