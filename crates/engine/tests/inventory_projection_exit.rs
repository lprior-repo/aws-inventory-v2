mod postgres_support;
use inventory_core::{inventory::Observation, record::Value};
use inventory_engine::inventory::{PgStore, ProjectionAck, ProjectionStore};
use postgres_support::{TestResult, registry};
#[path = "postgres_support/pages.rs"]
#[allow(
    dead_code,
    reason = "shared via #[path]; this target only needs terminal pages"
)]
mod pages;
use pages::{key, observation, terminal_page};

async fn commit_sweep(
    store: &PgStore,
    sweep: &str,
    observations: Vec<Observation>,
    at: i64,
) -> TestResult {
    let lease = pages::planned_seed(store, sweep).await?;
    store
        .commit_page(terminal_page(lease, observations, at))
        .await?;
    Ok(())
}

async fn acknowledge_initial(store: &PgStore, expected: usize) -> TestResult {
    let delivered = store.drain_projection(100).await?;
    assert_eq!(delivered.len(), expected, "initial upserts");
    for entry in delivered {
        assert!(!entry.deleted, "initial observation must not be a deletion");
        let key = entry.key.ok_or("initial observation has no resource key")?;
        let ack = ProjectionAck::new(key, entry.revision)?;
        assert_eq!(store.ack_projection(ack).await?, 1);
    }
    Ok(())
}

#[tokio::test]
async fn given_one_changed_resource_when_reprojecting_then_only_that_key_is_sent() -> TestResult {
    pages::run(async |store, _pool, _| {
        commit_sweep(
            store,
            "initial",
            vec![
                observation("thing-1", [(2, Value::Int(7))], Default::default())?,
                observation("thing-2", [], Default::default())?,
            ],
            101,
        )
        .await?;
        acknowledge_initial(store, 2).await?;

        commit_sweep(
            store,
            "re-sweep",
            vec![
                observation("thing-1", [(2, Value::Int(8))], Default::default())?,
                observation("thing-2", [], Default::default())?,
            ],
            201,
        )
        .await?;

        let pending = store.drain_projection(100).await?;
        let changed_key = key("thing-1")?;
        assert!(
            matches!(pending.as_slice(), [entry] if entry.key.as_ref() == Some(&changed_key)
                && !entry.deleted && !entry.full_rebuild),
            "expected only an upsert for {changed_key:?}, got {pending:?}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn given_deleted_resource_when_projecting_then_deletion_entry_is_sent() -> TestResult {
    pages::run(async |store, _pool, _| {
        commit_sweep(
            store,
            "initial",
            vec![observation("thing-1", [], Default::default())?],
            101,
        )
        .await?;
        acknowledge_initial(store, 1).await?;

        commit_sweep(store, "first-miss", Vec::new(), 201).await?;
        let pending = store.drain_projection(100).await?;
        assert!(
            pending.is_empty(),
            "first miss must not enqueue a deletion: {pending:?}"
        );

        commit_sweep(store, "second-miss", Vec::new(), 301).await?;

        let pending = store.drain_projection(100).await?;
        let deleted_key = key("thing-1")?;
        assert!(
            matches!(pending.as_slice(), [entry] if entry.key.as_ref() == Some(&deleted_key)
                && entry.deleted && !entry.full_rebuild),
            "expected only a deletion for {deleted_key:?}, got {pending:?}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and a fresh local INVENTORY_TEST_FALKORDB_PORT"]
async fn failed_batch_commit_replays_all_delivered_nodes_without_duplicates() -> TestResult {
    use inventory_engine::inventory::{ProjectionError, run_projection};
    use inventory_graph::{GraphBackend, falkor::FalkorDb};

    let port = std::env::var("INVENTORY_TEST_FALKORDB_PORT")?.parse::<std::num::NonZeroU16>()?;
    let endpoint = format!("redis://127.0.0.1:{port}");
    let mut connection = redis::Client::open(endpoint.as_str())?
        .get_multiplexed_async_connection()
        .await?;
    let graphs: Vec<String> = redis::cmd("GRAPH.LIST")
        .query_async(&mut connection)
        .await?;
    if !graphs.is_empty() {
        return Err("the test requires an empty disposable graph server".into());
    }
    let graph = FalkorDb::connect(&endpoint, "inventory_ack_replay")?;
    pages::run(async |store, pool, _| {
        let expected = vec![key("thing-a")?, key("thing-b")?];
        commit_sweep(
            store,
            "ack-retry",
            vec![
                observation("thing-a", [], Default::default())?,
                observation("thing-b", [], Default::default())?,
            ],
            101,
        )
        .await?;
        let before = store.drain_projection(10).await?;
        assert_eq!(before.len(), 2);
        // Fire only for one statement deleting both rows. Two independent
        // per-resource transactions would silently pass this trigger.
        sqlx::raw_sql(
            "CREATE FUNCTION inventory.reject_pair() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN
               IF (SELECT count(*) FROM removed) = 2 THEN
                 RAISE EXCEPTION 'injected pair failure';
               END IF;
               RETURN NULL;
             END $$;
             CREATE TRIGGER reject_pair AFTER DELETE ON inventory.projection_outbox
               REFERENCING OLD TABLE AS removed FOR EACH STATEMENT
               EXECUTE FUNCTION inventory.reject_pair();",
        )
        .execute(pool)
        .await?;
        let failed = run_projection(store, &graph, 10).await;
        assert!(
            matches!(failed, Err(ProjectionError::Store(_))),
            "{failed:?}"
        );
        let mut actual = graph.node_keys(None, 10).await?;
        actual.sort_unstable();
        assert_eq!(actual, expected);
        assert_eq!(store.drain_projection(10).await?, before);
        sqlx::query("DROP TRIGGER reject_pair ON inventory.projection_outbox")
            .execute(pool)
            .await?;
        let delivered = run_projection(store, &graph, 10).await?;
        assert_eq!(delivered.acknowledged, 2);
        assert_eq!(delivered.pending, 0);
        let mut actual = graph.node_keys(None, 10).await?;
        actual.sort_unstable();
        assert_eq!(actual, expected);
        check_failed_prefix(store, pool, &graph).await
    })
    .await?;
    let window = FalkorDb::connect(&endpoint, "inventory_window_fanout")?;
    pages::run(async |store, _, _| check_window_fanout(store, &window).await).await?;
    let scale = FalkorDb::connect(&endpoint, "inventory_isolated_scale")?;
    let connection = tokio::sync::Mutex::new(connection);
    pages::run(async |store, pool, _| {
        let mut connection = connection.lock().await;
        check_isolated_scale(store, pool, &scale, &mut connection).await
    })
    .await
}

async fn check_window_fanout(
    store: &PgStore,
    graph: &inventory_graph::falkor::FalkorDb,
) -> TestResult {
    use inventory_engine::inventory::run_projection;
    use inventory_graph::GraphBackend;

    let ids = (0..20)
        .map(|n| format!("window-{n:02}"))
        .collect::<Vec<_>>();
    let initial = ids
        .iter()
        .map(|id| observation(id, [(2, Value::Int(1))], Default::default()))
        .collect::<TestResult<Vec<_>>>()?;
    commit_sweep(store, "window-initial", initial, 101).await?;
    let created = run_projection(store, graph, 20).await?;
    assert_eq!((created.acknowledged, created.pending), (20, 0));

    let changed = ids
        .iter()
        .map(|id| observation(id, [(2, Value::Int(2))], Default::default()))
        .collect::<TestResult<Vec<_>>>()?;
    commit_sweep(store, "window-update", changed, 201).await?;
    let updated = run_projection(store, graph, 20).await?;
    assert_eq!((updated.acknowledged, updated.pending), (20, 0));
    let actual = graph.node_keys(None, 100).await?;
    for id in &ids {
        let node = key(id)?;
        assert!(actual.contains(&node), "missing projected node {node:?}");
    }
    Ok(())
}

// Break the second snapshot read after a real graph write. The third entry
// must not reach the graph before a successful retry of the second.
async fn check_failed_prefix(
    store: &PgStore,
    pool: &sqlx::PgPool,
    graph: &inventory_graph::falkor::FalkorDb,
) -> TestResult {
    use inventory_engine::inventory::{ProjectionError, StoreError, run_projection};
    use inventory_graph::GraphBackend;

    let mut expected = vec![key("thing-a")?, key("thing-b")?];
    let observations = ["new-a", "new-b", "new-c"]
        .map(|id| observation(id, [], Default::default()))
        .into_iter()
        .collect::<TestResult<Vec<_>>>()?;
    commit_sweep(store, "ack-prefix", observations, 201).await?;
    let pending = store.drain_projection(10).await?;
    let [first, second, third] = pending.as_slice() else {
        return Err("expected three new projections".into());
    };
    let bad_id = second
        .key
        .as_ref()
        .ok_or("missing resource key")?
        .id
        .as_str();
    let hash: Vec<u8> =
        sqlx::query_scalar("SELECT content_hash FROM inventory.resources WHERE id=$1")
            .bind(bad_id)
            .fetch_one(pool)
            .await?;
    sqlx::query("UPDATE inventory.resources SET content_hash=decode('00','hex') WHERE id=$1")
        .bind(bad_id)
        .execute(pool)
        .await?;
    let result = run_projection(store, graph, 10).await;
    assert!(matches!(
        result,
        Err(ProjectionError::Store(StoreError::Invalid(
            "resource content hash length"
        )))
    ));
    assert_eq!(
        store.drain_projection(10).await?,
        [second.clone(), third.clone()]
    );
    expected.push(first.key.clone().ok_or("missing prefix key")?);
    expected.sort_unstable();
    let mut actual = graph.node_keys(None, 10).await?;
    actual.sort_unstable();
    assert_eq!(actual, expected);

    sqlx::query("UPDATE inventory.resources SET content_hash=$2 WHERE id=$1")
        .bind(bad_id)
        .bind(hash)
        .execute(pool)
        .await?;
    let report = run_projection(store, graph, 10).await?;
    assert_eq!((report.acknowledged, report.pending), (2, 0));
    expected.push(second.key.clone().ok_or("missing failed key")?);
    expected.push(third.key.clone().ok_or("missing suffix key")?);
    expected.sort_unstable();
    let mut actual = graph.node_keys(None, 10).await?;
    actual.sort_unstable();
    assert_eq!(actual, expected);
    Ok(())
}

#[tokio::test]
#[ignore = "PostgreSQL diagnostic comparing durable acknowledgement costs"]
async fn compare_single_and_grouped_projection_acknowledgements() -> TestResult {
    use std::time::Instant;

    pages::run(async |store, _, _| {
        let observations = (0..1000)
            .map(|n| observation(&format!("item-{n:04}"), [], Default::default()))
            .collect::<TestResult<Vec<_>>>()?;
        commit_sweep(store, "ack-cost", observations, 101).await?;
        let pending = store.drain_projection(1000).await?;
        let acks = pending
            .into_iter()
            .map(|entry| {
                Ok(ProjectionAck::new(
                    entry.key.ok_or("unexpected rebuild")?,
                    entry.revision,
                )?)
            })
            .collect::<TestResult<Vec<_>>>()?;
        assert_eq!(acks.len(), 1000);
        assert_eq!(store.ack_projection_batch(&[]).await?, 0);
        let mut oversized = acks.clone();
        oversized.push(acks.first().ok_or("missing first row")?.clone());
        assert!(store.ack_projection_batch(&oversized).await.is_err());
        assert_eq!(store.projection_state().await?.pending, 1000);
        let (individual, grouped) = acks.split_at_checked(500).ok_or("missing cohort")?;
        let start = Instant::now();
        for ack in individual {
            assert_eq!(store.ack_projection(ack.clone()).await?, 1);
        }
        let singles = start.elapsed();
        let start = Instant::now();
        assert_eq!(store.ack_projection_batch(grouped).await?, 500);
        let batch = start.elapsed();
        assert_eq!(store.projection_state().await?.pending, 0);
        eprintln!(
            "PostgreSQL acknowledgements per 500 rows, individual {singles:?}, grouped {batch:?}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn isolated_projection_requires_clean_endpoints_in_the_same_snapshot() -> TestResult {
    pages::run(async |store, pool, _| {
        let observations = ["alone", "from", "to", "tagged"]
            .map(|id| observation(id, [], Default::default()))
            .into_iter()
            .collect::<TestResult<Vec<_>>>()?;
        commit_sweep(store, "isolation-guard", observations, 101).await?;
        let (alone, from, to, tagged) = (key("alone")?, key("from")?, key("to")?, key("tagged")?);
        let ordered = store.isolated_resources(&[&to, &from, &alone]).await?;
        assert_eq!(
            ordered.iter().map(|r| &r.key).collect::<Vec<_>>(),
            [&to, &from, &alone]
        );
        sqlx::raw_sql(
            "INSERT INTO inventory.tags SELECT account,region,kind,id,'team','cloud'
             FROM inventory.resources WHERE id='tagged';
             INSERT INTO inventory.edges SELECT a.account,a.region,a.kind,a.id,
                 b.account,b.region,b.kind,b.id,'references','test'
             FROM inventory.resources a CROSS JOIN inventory.resources b
             WHERE a.id='from' AND b.id='to';",
        )
        .execute(pool)
        .await?;
        let absent = key("absent")?;
        for other in [&from, &to, &tagged, &absent] {
            assert!(store.isolated_resources(&[&alone, other]).await?.is_empty());
        }
        assert_eq!(store.isolated_resources(&[&alone]).await?.len(), 1);
        assert!(store.isolated_resources(&[]).await.is_err());
        assert!(store.isolated_resources(&[&alone; 65]).await.is_err());
        Ok(())
    })
    .await
}

async fn check_isolated_scale(
    store: &PgStore,
    pool: &sqlx::PgPool,
    graph: &inventory_graph::falkor::FalkorDb,
    connection: &mut redis::aio::MultiplexedConnection,
) -> TestResult {
    use inventory_engine::inventory::run_projection;
    use inventory_graph::{GraphBackend, NodeRow};
    use std::time::Instant;

    let observations = (0..1000)
        .map(|n| observation(&format!("fast-{n:04}"), [], Default::default()))
        .collect::<TestResult<Vec<_>>>()?;
    commit_sweep(store, "isolated-scale", observations, 101).await?;
    let name = "owner's db \\ λ";
    sqlx::query("UPDATE inventory.resources SET name=$1 WHERE id='fast-0001'")
        .bind(name)
        .execute(pool)
        .await?;
    let start = Instant::now();
    let delivered = run_projection(store, graph, 1000).await?;
    eprintln!(
        "1,000 isolated resources, projection through durable acknowledgement {:?}",
        start.elapsed()
    );
    assert_eq!((delivered.acknowledged, delivered.pending), (1000, 0));
    let mut actual = graph.node_keys(None, 1001).await?;
    actual.sort_unstable();
    let expected = (0..1000)
        .map(|n| key(&format!("fast-{n:04}")))
        .collect::<TestResult<Vec<_>>>()?;
    assert_eq!(actual, expected);

    let value: redis::Value = redis::cmd("GRAPH.RO_QUERY")
        .arg("inventory_isolated_scale")
        .arg("MATCH (n:Resource {id:'fast-0001'}) RETURN n.name,n.content_hash")
        .query_async(connection)
        .await?;
    let digest: String = sqlx::query_scalar(
        "SELECT encode(content_hash,'hex') FROM inventory.resources WHERE id='fast-0001'",
    )
    .fetch_one(pool)
    .await?;
    let redis::Value::Array(parts) = value else {
        return Err("graph reply missing".into());
    };
    assert_eq!(
        parts.get(1),
        Some(&redis::Value::Array(vec![redis::Value::Array(vec![
            redis::Value::BulkString(name.as_bytes().to_vec()),
            redis::Value::BulkString(digest.into_bytes())
        ])]))
    );

    // An existing key in either position must prevent the entire CREATE.
    let old = NodeRow {
        key: key("fast-0001")?,
        name: None,
        content_hash: [0; 32],
    };
    let new = NodeRow {
        key: key("never-insert")?,
        name: None,
        content_hash: [1; 32],
    };
    assert!(
        !graph
            .try_create_isolated(&[old.clone(), new.clone()])
            .await?
    );
    assert!(!graph.try_create_isolated(&[new.clone(), old]).await?);
    assert!(!graph.try_create_isolated(&[new.clone(), new]).await?);
    let mut unchanged = graph.node_keys(None, 1001).await?;
    unchanged.sort_unstable();
    assert_eq!(unchanged, expected);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn batch_ack_keeps_projection_outbox_count_exact_and_repairs_missing_ledger() -> TestResult {
    pages::run(async |store, pool, _| {
        commit_sweep(
            store,
            "batch-ack-ledger-initial",
            vec![
                observation("ledger-a", [], Default::default())?,
                observation("ledger-b", [], Default::default())?,
                observation("ledger-c", [], Default::default())?,
            ],
            101,
        )
        .await?;
        let delivered = store.drain_projection(10).await?;
        if delivered.len() != 3 {
            return Err(format!("expected three delivered keys, got {}", delivered.len()).into());
        }
        let receipt = |id: &str| -> TestResult<(ProjectionAck, i64)> {
            let expected = key(id)?;
            let entry = delivered.iter().find(|entry| entry.key.as_ref() == Some(&expected))
                .ok_or("missing original delivery")?;
            Ok((ProjectionAck::new(expected, entry.revision)?, entry.revision))
        };
        let (stale_a, old_revision) = receipt("ledger-a")?;
        let (b, _) = receipt("ledger-b")?;
        let (c, _) = receipt("ledger-c")?;
        commit_sweep(store, "batch-ack-ledger-update", vec![
            observation("ledger-a", [(2, Value::Int(2))], Default::default())?,
            observation("ledger-b", [], Default::default())?,
            observation("ledger-c", [], Default::default())?,
        ], 201).await?;
        check_backlog(store, pool, 3).await?;
        let mixed = [stale_a.clone(), b.clone(), b, c];
        if store.ack_projection_batch(&mixed).await? != 2 {
            return Err("mixed receipts must remove exactly B and C".into());
        }
        check_backlog(store, pool, 1).await?;
        if store.ack_projection_batch(&mixed).await? != 0 {
            return Err("repeated receipts removed a queued revision".into());
        }
        check_backlog(store, pool, 1).await?;
        sqlx::query("DELETE FROM inventory.metadata WHERE key='projection_outbox_pending_count'")
            .execute(pool).await?;
        if store.ack_projection_batch(&[stale_a]).await? != 0 {
            return Err("stale receipt removed the newer A revision".into());
        }
        check_backlog(store, pool, 1).await?;
        let pending = store.drain_projection(10).await?;
        let expected = key("ledger-a")?;
        if !matches!(pending.as_slice(), [a] if a.key.as_ref()==Some(&expected) && a.revision > old_revision) {
            return Err("newer ledger-a revision did not survive acknowledgement".into());
        }
        Ok(())
    }).await
}

async fn check_backlog(store: &PgStore, pool: &sqlx::PgPool, expected: i64) -> TestResult {
    // Read the ledger before projection_state can repair a missing counter.
    let (rows, ledger): (i64, Option<Vec<u8>>) = sqlx::query_as(
        "SELECT count(*), (SELECT value FROM inventory.metadata WHERE key='projection_outbox_pending_count') FROM inventory.projection_outbox"
    ).fetch_one(pool).await?;
    if rows != expected || ledger != Some(expected.to_string().into_bytes()) {
        return Err(
            format!("expected {expected} pending, got {rows} rows and ledger {ledger:?}").into(),
        );
    }
    if store.projection_state().await?.pending != u64::try_from(expected)? {
        return Err("projection_state reported the wrong pending count".into());
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn upgrade_repairs_plausible_overcount_once_without_changing_pending_revisions() -> TestResult
{
    use inventory_core::catalog::runtime::RuntimeCatalog;
    use inventory_engine::inventory::{DatabaseUrl, PgWriteConfig};
    pages::run(async |store, pool, url| {
        commit_sweep(store, "upgrade-count", vec![observation("upgrade", [], Default::default())?],101).await?;
        let before = store.drain_projection(10).await?;
        sqlx::raw_sql("DELETE FROM inventory.metadata WHERE key='projection_batch_accounting';
            UPDATE inventory.metadata SET value=convert_to('32','UTF8') WHERE key='projection_outbox_pending_count'")
            .execute(pool).await?;
        let (_, bytes) = registry(1, None)?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let url = DatabaseUrl::parse(url)?;
        let (first, second) = tokio::try_join!(
            PgStore::open(&url, PgWriteConfig::default(), &catalog),
            PgStore::open(&url, PgWriteConfig::default(), &catalog)
        )?;
        check_backlog(&first, pool, 1).await?;
        let versions: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.metadata WHERE key='projection_batch_accounting' AND value=convert_to('1','UTF8')").fetch_one(pool).await?;
        if versions != 1 || second.drain_projection(10).await? != before {
            return Err("upgrade failed to mark completion or changed the queued revision".into());
        }
        first.close().await;
        second.close().await;
        Ok(())
    }).await
}
