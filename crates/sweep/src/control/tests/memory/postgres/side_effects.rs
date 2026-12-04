use super::super::{OTHER_ACCOUNT, collect_with_page_limit};
use super::{
    ACCOUNT, DatabaseUrl, Duration, PgConnection, PgStore, PgWriteConfig, StoreError, TestDatabase,
    TestResult, collect, loopback_admin, peer,
};
use sqlx::Connection;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires a loopback PostgreSQL 18+ INVENTORY_POSTGRES_URL"]
async fn memory_shadow_rejects_partial_and_existing_account_without_changing_publication()
-> TestResult {
    let admin = loopback_admin()?;
    let (summary, partial, registry) =
        collect_with_page_limit(peer::Mode::Normal, false, 1, 1).await?;
    assert_eq!(summary.outcomes.partial, 1);
    assert_eq!(partial.summary().resources_observed, 1);
    let (_, other, _) = collect(peer::Mode::AlternateAccount, false, 1).await?;
    let (_, fresh, _) = collect(peer::Mode::Normal, false, 1).await?;
    let (_, duplicate, _) = collect(peer::Mode::Normal, false, 1).await?;
    let database = TestDatabase::create(&admin).await?;
    let result = tokio::time::timeout(Duration::from_secs(30), async {
        let url = database.url();
        let store = PgStore::create(
            &DatabaseUrl::parse(url)?,
            registry,
            PgWriteConfig::default(),
        )
        .await?;
        let result = async {
            assert!(matches!(
                store.publish_memory_shadow(partial).await,
                Err(StoreError::Invalid(
                    "memory shadow requires complete collection"
                ))
            ));
            let empty = snapshot(url, ACCOUNT).await?;
            assert!(empty.is_empty());

            let other_sweep = other.sweep().as_str().to_owned();
            assert_eq!(other.account().as_str(), OTHER_ACCOUNT);
            store.publish_memory_shadow(other).await?;
            let other_rows = snapshot(url, OTHER_ACCOUNT).await?;
            assert_published(&other_rows, &other_sweep);
            assert_eq!(snapshot(url, ACCOUNT).await?, empty);

            let fresh_sweep = fresh.sweep().as_str().to_owned();
            store
                .validate_memory_shadow_account(fresh.account())
                .await?;
            store.publish_memory_shadow(fresh).await?;
            let fresh_rows = snapshot(url, ACCOUNT).await?;
            assert_published(&fresh_rows, &fresh_sweep);
            assert!(matches!(
                store
                    .validate_memory_shadow_account(duplicate.account())
                    .await,
                Err(StoreError::Invalid(
                    "memory shadow requires a fresh unfenced account and sweep"
                ))
            ));
            assert_eq!(snapshot(url, OTHER_ACCOUNT).await?, other_rows);

            assert!(matches!(
                store.publish_memory_shadow(duplicate).await,
                Err(StoreError::Invalid(
                    "memory shadow requires a fresh unfenced account and sweep"
                ))
            ));
            assert_eq!(snapshot(url, ACCOUNT).await?, fresh_rows);
            assert_eq!(snapshot(url, OTHER_ACCOUNT).await?, other_rows);
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        }
        .await;
        store.close().await;
        result
    })
    .await;
    let cleanup = database.finish().await;
    result??;
    cleanup?;
    Ok(())
}

type SnapshotRow = (String, String, String);

async fn snapshot(url: &str, account: &str) -> TestResult<Vec<SnapshotRow>> {
    let mut reader = PgConnection::connect(url).await?;
    let rows = sqlx::query_as(
        "SELECT 'marker', s.sweep_id, to_jsonb(s)::text FROM inventory.sweeps s WHERE s.account=$1
         UNION ALL
         SELECT 'resource', r.id, to_jsonb(r)::text FROM inventory.resources r WHERE r.account=$1
         UNION ALL
         SELECT 'scope', rs.id, to_jsonb(rs)::text FROM inventory.resource_scopes rs WHERE rs.account=$1
         ORDER BY 1,2,3",
    )
    .bind(account)
    .fetch_all(&mut reader)
    .await?;
    reader.close().await?;
    Ok(rows)
}

fn assert_published(rows: &[SnapshotRow], sweep: &str) {
    let keys: Vec<_> = rows
        .iter()
        .map(|(kind, key, _)| (kind.as_str(), key.as_str()))
        .collect();
    assert_eq!(
        keys,
        [
            ("marker", sweep),
            ("resource", "item/one"),
            ("resource", "item/two"),
            ("scope", "item/one"),
            ("scope", "item/two"),
        ]
    );
}
