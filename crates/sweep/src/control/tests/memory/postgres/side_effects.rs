use super::super::{OTHER_ACCOUNT, collect_with_page_limit};
use super::{
    ACCOUNT, DatabaseUrl, Duration, PgConnection, PgStore, PgWriteConfig, StoreError, TestDatabase,
    TestResult, collect, loopback_admin, peer,
};
use sqlx::Connection;
use tokio_util::sync::CancellationToken;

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
            assert_published(&other_rows, &other_sweep, OTHER_ACCOUNT);
            assert_eq!(snapshot(url, ACCOUNT).await?, empty);

            let fresh_sweep = fresh.sweep().as_str().to_owned();
            store
                .validate_memory_shadow_account(fresh.account())
                .await?;
            store.publish_memory_shadow(fresh).await?;
            let fresh_rows = snapshot(url, ACCOUNT).await?;
            assert_published(&fresh_rows, &fresh_sweep, ACCOUNT);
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires a loopback PostgreSQL 18+ INVENTORY_POSTGRES_URL"]
async fn cancellation_during_blocked_shadow_publication_rolls_back_and_releases_connections()
-> TestResult {
    let admin = loopback_admin()?;
    let (_, trace, registry) = collect(peer::Mode::Normal, false, 1).await?;
    let database = TestDatabase::create(&admin).await?;
    let result = async {
        let url = database.url();
        let store = PgStore::create(
            &DatabaseUrl::parse(url)?,
            registry,
            PgWriteConfig::default(),
        )
        .await?;
        let mut blocker = PgConnection::connect(url).await?;
        sqlx::query(
            "CREATE FUNCTION inventory.wait_for_shadow_test() RETURNS trigger
             LANGUAGE plpgsql AS $$ BEGIN
               PERFORM pg_advisory_xact_lock(935172, 432291);
               RETURN NEW;
             END $$",
        )
        .execute(&mut blocker)
        .await?;
        sqlx::query(
            "CREATE TRIGGER wait_for_shadow_test BEFORE INSERT ON inventory.sweeps
             FOR EACH ROW EXECUTE FUNCTION inventory.wait_for_shadow_test()",
        )
        .execute(&mut blocker)
        .await?;
        sqlx::query("SELECT pg_advisory_lock(935172, 432291)")
            .execute(&mut blocker)
            .await?;

        {
            let cancellation = CancellationToken::new();
            let publication = store.publish_memory_shadow_with_cancel(trace, &cancellation);
            tokio::pin!(publication);
            let blocked = tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let blocked: bool = sqlx::query_scalar(
                        "SELECT EXISTS(SELECT 1 FROM pg_stat_activity
                         WHERE datname=current_database() AND wait_event_type='Lock'
                           AND query ILIKE '%INSERT INTO inventory.sweeps%')",
                    )
                    .fetch_one(&mut blocker)
                    .await?;
                    if blocked {
                        return Ok::<_, sqlx::Error>(());
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            });
            tokio::select! {
                _ = &mut publication => {
                    let _ = sqlx::query("SELECT pg_advisory_unlock(935172, 432291)")
                        .execute(&mut blocker)
                        .await;
                    return Err(StoreError::Invalid("shadow publication bypassed its blocked marker insert").into());
                }
                result = blocked => {
                    result
                        .map_err(|_| StoreError::Invalid("shadow publication did not block at marker insert"))??;
                }
            }

            cancellation.cancel();
            let interrupted = tokio::time::timeout(Duration::from_secs(5), &mut publication)
                .await
                .map_err(|_| StoreError::Invalid("cancelled shadow publication did not return"))?;
            assert!(matches!(interrupted, Err(StoreError::Cancelled)));
        }
        let unlocked: bool = sqlx::query_scalar("SELECT pg_advisory_unlock(935172, 432291)")
            .fetch_one(&mut blocker)
            .await?;
        assert!(unlocked);
        blocker.close().await?;
        store.close().await;
        super::assert_no_publication(url).await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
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

fn assert_published(rows: &[SnapshotRow], sweep: &str, account: &str) {
    let one = format!("arn:aws:sqs:us-east-1:{account}:queue-one");
    let two = format!("arn:aws:sqs:us-east-1:{account}:queue-two");
    let keys: Vec<_> = rows
        .iter()
        .map(|(kind, key, _)| (kind.as_str(), key.as_str()))
        .collect();
    assert_eq!(
        keys,
        [
            ("marker", sweep),
            ("resource", one.as_str()),
            ("resource", two.as_str()),
            ("scope", one.as_str()),
            ("scope", two.as_str()),
        ]
    );
}
