use super::*;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_ambiguous_group_when_candidates_are_tombstoned_then_resolution_recovers_unique_and_then_unresolved()
-> TestResult {
    let bytes = fixture::compiled_candidates()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    source(&store, &catalog).await?;
    persist(
        &store,
        &catalog,
        "ListBrowserSettings",
        json!({"browserSettings":[{"browserSettingsArn":BROWSER}]}),
        2,
    )
    .await?;
    persist(
        &store,
        &catalog,
        "ListUserSettings",
        json!({"userSettings":[{"userSettingsArn":USER,"browserSettingsArn":BROWSER}]}),
        4,
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("ambiguous".to_owned())));
    persist(
        &store,
        &catalog,
        "ListUserSettings",
        json!({"userSettings":[]}),
        5,
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("ambiguous".to_owned())));
    persist(
        &store,
        &catalog,
        "ListUserSettings",
        json!({"userSettings":[]}),
        6,
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("resolved".to_owned())));
    assert_eq!(
        crate::test_store::projection_edges_for(&store, &key()?, None, 100)
            .await?
            .edges
            .first()
            .ok_or("surviving target edge absent")?
            .to
            .id
            .as_str(),
        BROWSER
    );
    persist(
        &store,
        &catalog,
        "ListBrowserSettings",
        json!({"browserSettings":[]}),
        7,
    )
    .await?;
    persist(
        &store,
        &catalog,
        "ListBrowserSettings",
        json!({"browserSettings":[]}),
        8,
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("unresolved".to_owned())));
    assert_eq!(
        crate::test_store::projection_edges_for(&store, &key()?, None, 100)
            .await?
            .edges,
        Vec::new()
    );
    assert_eq!(
        crate::test_store::projection_resources(&store, None, 100)
            .await?
            .len(),
        1
    );
    store.close().await;
    pool.close().await;
    let reopened = crate::test_store::open(&database).await?;
    persist(
        &reopened,
        &catalog,
        "ListBrowserSettings",
        json!({"browserSettings":[{"browserSettingsArn":BROWSER}]}),
        9,
    )
    .await?;
    let resolved_pool = crate::test_store::reader(&database).await?;
    assert_eq!(
        status(&resolved_pool).await?,
        (1, Some("resolved".to_owned()))
    );
    assert_eq!(
        crate::test_store::projection_resources(&reopened, None, 100)
            .await?
            .len(),
        2
    );
    assert_eq!(
        crate::test_store::projection_edges_for(&reopened, &key()?, None, 100)
            .await?
            .edges
            .len(),
        1
    );
    assert_eq!(
        crate::test_store::projection_edges_for(&reopened, &key()?, None, 100)
            .await?
            .edges
            .first()
            .ok_or("restored edge absent")?
            .to
            .id
            .as_str(),
        BROWSER
    );
    persist(
        &reopened,
        &catalog,
        "ListUserSettings",
        json!({"userSettings":[{"userSettingsArn":USER,"browserSettingsArn":BROWSER}]}),
        10,
    )
    .await?;
    assert_eq!(
        status(&resolved_pool).await?,
        (1, Some("ambiguous".to_owned()))
    );
    assert_eq!(
        crate::test_store::projection_edges_for(&reopened, &key()?, None, 100)
            .await?
            .edges,
        Vec::new()
    );
    reopened.close().await;
    resolved_pool.close().await;
    database.finish().await?;
    Ok(())
}
