use super::*;
#[path = "candidate_tests/retirement.rs"]
mod retirement;
const USER: &str = "arn:aws:workspaces-web:us-east-1:123456789012:userSettings/u-1";

async fn status(pool: &PgPool) -> TestResult<(i64, Option<String>)> {
    let row = sqlx::query("SELECT count(*) AS count,min(resolution) AS resolution FROM unresolved_refs WHERE from_id=$1")
        .bind(PORTAL)
        .fetch_one(pool)
        .await?;
    let result = (row.try_get("count")?, row.try_get("resolution")?);
    Ok(result)
}

async fn source(store: &PgStore, catalog: &RuntimeCatalog<'_>) -> TestResult {
    persist(
        store,
        catalog,
        "ListPortals",
        json!({"portals":[{"portalArn":PORTAL,"browserSettingsArn":BROWSER}]}),
        1,
    )
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_candidate_group_before_targets_when_unique_then_ambiguous_then_unique_again_edges_follow_observed_evidence()
-> TestResult {
    let bytes = fixture::compiled_candidates()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    source(&store, &catalog).await?;
    assert_eq!(status(&pool).await?, (1, Some("unresolved".to_owned())));
    assert_eq!(
        crate::test_store::projection_edges_for(&store, &key()?, None, 100)
            .await?
            .edges,
        Vec::new()
    );
    persist(
        &store,
        &catalog,
        "ListBrowserSettings",
        json!({"browserSettings":[{"browserSettingsArn":BROWSER}]}),
        3,
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("resolved".to_owned())));
    assert_eq!(
        crate::test_store::projection_edges_for(&store, &key()?, None, 100)
            .await?
            .edges
            .first()
            .ok_or("unique edge absent")?
            .to
            .kind
            .as_str(),
        "AWS::WorkSpacesWeb::BrowserSettings"
    );
    persist(
        &store,
        &catalog,
        "ListUserSettings",
        json!({"userSettings":[{"userSettingsArn":USER,"browserSettingsArn":BROWSER}]}),
        4,
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("ambiguous".to_owned())));
    assert_eq!(
        crate::test_store::projection_edges_for(&store, &key()?, None, 100)
            .await?
            .edges,
        Vec::new()
    );
    persist(
        &store,
        &catalog,
        "ListUserSettings",
        json!({"userSettings":[{"userSettingsArn":USER}]}),
        5,
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("resolved".to_owned())));
    assert_eq!(
        crate::test_store::projection_edges_for(&store, &key()?, None, 100)
            .await?
            .edges
            .first()
            .ok_or("restored edge absent")?
            .to
            .id
            .as_str(),
        BROWSER
    );
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_observed_candidate_before_group_when_reference_arrives_then_only_actual_kind_resolves()
-> TestResult {
    let bytes = fixture::compiled_candidates()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    persist(
        &store,
        &catalog,
        "ListUserSettings",
        json!({"userSettings":[{"userSettingsArn":USER,"browserSettingsArn":BROWSER}]}),
        0,
    )
    .await?;
    source(&store, &catalog).await?;
    assert_eq!(status(&pool).await?, (1, Some("resolved".to_owned())));
    let edges = crate::test_store::projection_edges_for(&store, &key()?, None, 100)
        .await?
        .edges;
    assert_eq!(edges.len(), 1);
    assert_eq!(
        edges.first().ok_or("target edge absent")?.to.kind.as_str(),
        "AWS::WorkSpacesWeb::UserSettings"
    );
    assert_eq!(
        crate::test_store::projection_resources(&store, None, 100)
            .await?
            .len(),
        2
    );
    assert_eq!(
        edges.first().ok_or("target edge absent")?.to.id.as_str(),
        USER
    );
    persist(
        &store,
        &catalog,
        "ListBrowserSettings",
        json!({"browserSettings":[{"browserSettingsArn":BROWSER}]}),
        2,
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("ambiguous".to_owned())));
    assert_eq!(
        crate::test_store::projection_edges_for(&store, &key()?, None, 100)
            .await?
            .edges,
        Vec::new()
    );
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}

async fn reject_decoy(account: &str, region: &str) -> TestResult {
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
    let expected = edge_image(&store).await?;
    assert_eq!(
        expected,
        vec![(
            BROWSER.to_owned(),
            "USES_BROWSER_SETTINGS".to_owned(),
            inventory_core::inventory::EdgeSource::ReviewedRule
                .as_str()
                .to_owned()
        )]
    );
    let decoy = format!("arn:aws:workspaces-web:{region}:{account}:userSettings/decoy");
    persist_scoped(
        &store,
        &PersistScopedFixture { catalog: &catalog, operation: "ListUserSettings", body: json!({"userSettings":[{"userSettingsArn":decoy,"browserSettingsArn":BROWSER}]}), account, region, at: 3 },
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("resolved".to_owned())));
    assert_eq!(edge_image(&store).await?, expected);
    assert_eq!(
        crate::test_store::projection_resources(&store, None, 100)
            .await?
            .len(),
        3
    );
    persist_scoped(
        &store,
        &PersistScopedFixture { catalog: &catalog, operation: "ListUserSettings", body: json!({"userSettings":[{"userSettingsArn":decoy}]}), account, region, at: 4 },
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("resolved".to_owned())));
    assert_eq!(edge_image(&store).await?, expected);
    persist_scoped(
        &store,
        &PersistScopedFixture { catalog: &catalog, operation: "ListUserSettings", body: json!({"userSettings":[]}), account, region, at: 5 },
    )
    .await?;
    persist_scoped(
        &store,
        &PersistScopedFixture { catalog: &catalog, operation: "ListUserSettings", body: json!({"userSettings":[]}), account, region, at: 6 },
    )
    .await?;
    assert_eq!(status(&pool).await?, (1, Some("resolved".to_owned())));
    assert_eq!(edge_image(&store).await?, expected);
    assert_eq!(
        crate::test_store::projection_resources(&store, None, 100)
            .await?
            .len(),
        2
    );
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_same_candidate_value_in_another_account_when_observed_updated_and_deleted_then_reference_stays_in_its_owner_account()
-> TestResult {
    reject_decoy("999999999999", "us-east-1").await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_same_candidate_value_in_another_region_when_observed_updated_and_deleted_then_reference_stays_in_its_owner_region()
-> TestResult {
    reject_decoy("123456789012", "us-west-2").await
}
