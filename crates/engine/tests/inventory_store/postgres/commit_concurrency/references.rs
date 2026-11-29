use super::*;
use inventory_engine::inventory::InventoryStore;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn new_cross_account_source_waits_for_the_foreign_target_group() -> TestResult {
    run_with(cross_registry()?, async |store, pool, _| {
        collect_target(store, "target-initial", B, &arn(B)).await?;
        let value = arn(B);
        let mut source = page(
            store,
            "source-new",
            A,
            vec![observation(A, "source", "source-name")?],
            &[&value],
            false,
        )
        .await?;
        source.unresolved.push(reference(A, B, "references")?);
        let independent = simple(store, "source-independent", D).await?;
        let mut guard = pool.begin().await?;
        let blocker = pid(&mut guard).await?;
        lock_group(&mut guard, B).await?;
        let driver = async {
            let result = async {
                wait_blocked(pool, blocker, 1).await?;
                tokio::time::timeout(Duration::from_secs(3), store.commit_page(independent))
                    .await??;
                assert!(endpoints(pool).await?.is_empty());
                Ok::<_, Box<dyn std::error::Error>>(())
            }
            .await;
            guard.rollback().await?;
            result
        };
        let (committed, driver) = tokio::join!(store.commit_page(source), driver);
        committed?;
        driver?;
        assert_eq!(
            endpoints(pool).await?,
            [(B.to_owned(), "target".to_owned())]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn target_change_locks_incoming_sources_in_other_accounts() -> TestResult {
    run_with(cross_registry()?, async |store, pool, _| {
        blocked_target_change(store, pool, A).await
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn target_change_locks_other_targets_of_every_recomputed_source() -> TestResult {
    run_with(cross_registry()?, async |store, pool, _| {
        blocked_target_change(store, pool, C).await
    })
    .await
}

async fn blocked_target_change(
    store: &PgStore,
    pool: &PgPool,
    blocked_account: &str,
) -> TestResult {
    graph(store).await?;
    sqlx::query("DELETE FROM inventory.projection_outbox")
        .execute(pool)
        .await?;
    let target = page(
        store,
        "target-change",
        B,
        vec![observation(B, "target", "renamed")?],
        &[],
        false,
    )
    .await?;
    let independent = simple(store, "target-independent", D).await?;
    let mut guard = pool.begin().await?;
    let blocker = pid(&mut guard).await?;
    lock_group(&mut guard, blocked_account).await?;
    let driver = async {
        let result = async {
            wait_blocked(pool, blocker, 1).await?;
            tokio::time::timeout(Duration::from_secs(3), store.commit_page(independent)).await??;
            assert_eq!(endpoints(pool).await?.len(), 2);
            Ok::<_, Box<dyn std::error::Error>>(())
        }
        .await;
        guard.rollback().await?;
        result
    };
    let (changed, driver) = tokio::join!(store.commit_page(target), driver);
    changed?;
    driver?;
    assert_eq!(
        endpoints(pool).await?,
        [(C.to_owned(), "target".to_owned())]
    );
    let queued: std::collections::BTreeSet<_> = store
        .drain_projection(100)
        .await?
        .into_iter()
        .filter_map(|pending| pending.key.map(|key| key.account.as_str().to_owned()))
        .collect();
    assert_eq!(
        queued,
        [A.to_owned(), B.to_owned(), D.to_owned()]
            .into_iter()
            .collect()
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn concurrent_foreign_target_changes_leave_no_stale_edges_or_deadlock() -> TestResult {
    run_with(cross_registry()?, async |store, pool, url| {
        graph(store).await?;
        let first = page(store, "rename-b", B, vec![observation(B, "target", "renamed-b")?], &[], false).await?;
        let second = page(store, "rename-c", C, vec![observation(C, "target", "renamed-c")?], &[], false).await?;
        let peer = PgStore::open(url, PgWriteConfig::default()).await?;
        let results = tokio::time::timeout(Duration::from_secs(10), async {
            tokio::join!(store.commit_page(first), peer.commit_page(second))
        }).await;
        peer.close().await;
        let (first, second) = results?;
        first?;
        second?;
        assert!(endpoints(pool).await?.is_empty());
        let states: Vec<String> = sqlx::query_scalar("SELECT resolution FROM inventory.unresolved_refs WHERE from_account=$1 ORDER BY relation")
            .bind(A).fetch_all(pool).await?;
        assert_eq!(states, ["unresolved", "unresolved"]);
        Ok(())
    }).await
}

pub(super) async fn graph(store: &PgStore) -> TestResult {
    collect_target(store, "graph-b", B, &arn(B)).await?;
    collect_target(store, "graph-c", C, &arn(C)).await?;
    let first = arn(B);
    let second = arn(C);
    let mut source = page(
        store,
        "graph-a",
        A,
        vec![observation(A, "source", "source-name")?],
        &[&first, &second],
        true,
    )
    .await?;
    source.unresolved = vec![
        reference(A, B, "references")?,
        reference(A, C, "depends-on")?,
    ];
    store.commit_page(source).await?;
    Ok(())
}
