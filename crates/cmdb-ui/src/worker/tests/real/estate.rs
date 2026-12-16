use super::*;
use crate::data::Estate;
use crate::worker::projection::graph_node_key;
use fixtures::{await_event, everything_deployed, ui_edge};
use sqlx::{Connection, PgConnection};

async fn estate(worker: &DataWorker) -> TestResult<(Estate, Option<String>)> {
    let waited = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Some(event) = worker.test_estate()? {
                return Ok::<_, String>(event);
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .map_err(|_| "real worker published no estate map")??;
    match waited {
        WorkerEvent::Estate { estate, error } => Ok((estate, error)),
        other => Err(format!("expected the estate map, got {other:?}").into()),
    }
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn estate_relationship_read_retries_after_a_transient_table_lock_without_restarting_worker()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let relation = edge(
            &root(),
            &node(ACCOUNT, REGION, KIND, "neighbor"),
            "references",
            "model",
        );
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("neighbor", "neighbor")],
                std::slice::from_ref(&relation),
                1,
            )
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: everything_deployed,
                timeouts: RefreshTimeouts {
                    refresh: Duration::from_secs(1),
                    classify: Duration::from_secs(2),
                },
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (_, initial_rows, _) = snapshot(&worker).await?;
        assert_eq!(initial_rows.len(), 2);
        let (initial_estate, initial_error) = estate(&worker).await?;
        assert_eq!(initial_error, None);
        assert_eq!(initial_estate.edges.len(), 1);
        fixture
            .commit(
                "changed",
                ACCOUNT,
                REGION,
                &[
                    ("shared", "renamed"),
                    ("neighbor", "neighbor"),
                    ("extra", "extra"),
                ],
                &[relation],
                2,
            )
            .await?;

        let mut connection = PgConnection::connect(fixture.url()).await?;
        let mut transaction = connection.begin().await?;
        sqlx::query("LOCK TABLE inventory.edges IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *transaction)
            .await?;
        worker.refresh(Filter::default())?;
        let failed = await_event(&worker, true).await?;
        assert!(matches!(
            failed,
            WorkerEvent::Snapshot { error: Some(_), .. }
        ));
        transaction.rollback().await?;

        worker.refresh(Filter::default())?;
        let (_, recovered_rows, _) = snapshot(&worker).await?;
        assert_eq!(recovered_rows.len(), 3);
        assert!(recovered_rows.iter().any(|row| row.id == "extra"));
        let (recovered_estate, recovered_error) = estate(&worker).await?;
        assert_eq!(recovered_error, None);
        assert_eq!(recovered_estate.edges.len(), 1);
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_kinds_the_deployment_rule_does_not_know_when_worker_starts_then_nothing_is_listed_and_all_are_counted_unclassified()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("b", "neighbor")],
                &[],
                1,
            )
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (counts, rows, total) = snapshot(&worker).await?;
        assert_eq!((counts, rows, total), (Counts::default(), Vec::new(), 0));
        let (estate, error) = estate(&worker).await?;
        assert_eq!(error, None);
        assert_eq!(
            estate,
            Estate {
                unclassified: 2,
                ..Estate::default()
            }
        );
        drop(worker);
        fixture.finish().await
    })
}

/// Every record is deployed except one whose stored name is `hidden`.
fn deployed_unless_hidden(
    stored: inventory_deployment::Stored<'_>,
    _catalog: inventory_core::catalog::Catalog<'_>,
    _evidence: &inventory_deployment::Evidence,
) -> Result<inventory_deployment::Deployment, inventory_deployment::ClassifyError> {
    Ok(
        if stored.record.windows(6).any(|window| window == b"hidden") {
            inventory_deployment::Deployment::Excluded
        } else {
            inventory_deployment::Deployment::Deployed
        },
    )
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_relationship_to_an_excluded_record_when_estate_is_built_then_only_edges_between_deployed_resources_remain()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let a = root();
        let b = node(ACCOUNT, REGION, KIND, "b");
        let c = node(ACCOUNT, REGION, KIND, "c");
        let kept = edge(&b, &a, "references", "model");
        let rows = fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("b", "neighbor"), ("c", "hidden")],
                &[kept.clone(), edge(&c, &a, "references", "model")],
                1,
            )
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: deployed_unless_hidden,
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (counts, listed, total) = snapshot(&worker).await?;
        assert_eq!((counts.resources, total), (2, 2));
        let (estate, error) = estate(&worker).await?;
        assert_eq!(error, None);
        let mut deployed: Vec<_> = rows.into_iter().filter(|row| row.id != "c").collect();
        deployed.sort_by(|left, right| left.id.cmp(&right.id));
        assert_eq!(listed, deployed);
        assert_eq!(estate.nodes.as_slice(), deployed.as_slice());
        assert_eq!((estate.excluded, estate.unclassified), (1, 0));
        let kept = ui_edge(&kept)?;
        assert!(!estate.edges.is_empty());
        assert!(
            estate
                .edges
                .iter()
                .all(|edge| (edge.from.as_str(), edge.to.as_str())
                    == (kept.from.as_str(), kept.to.as_str())),
            "estate kept an edge to an excluded record: {:?}",
            estate.edges
        );
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_parallel_relationships_and_containment_when_estate_is_built_then_each_pair_is_drawn_once()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let a = root();
        let b = node(ACCOUNT, REGION, KIND, "b");
        let c = node(ACCOUNT, REGION, KIND, "c");
        let d = node(ACCOUNT, REGION, KIND, "d");
        let relationship = edge(&b, &a, "references", "model");
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[
                    ("shared", "root"),
                    ("b", "neighbor"),
                    ("c", "hidden"),
                    ("d", "child"),
                ],
                std::slice::from_ref(&relationship),
                1,
            )
            .await?;
        let pool = sqlx::PgPool::connect(fixture.url()).await?;
        let inserted = sqlx::query(
            "INSERT INTO inventory.edges \
             SELECT to_account, to_region, to_kind, to_id, \
                    from_account, from_region, from_kind, from_id, relation, source \
             FROM inventory.edges WHERE from_id = $1 AND to_id = $2",
        )
        .bind(&b.id)
        .bind(&a.id)
        .execute(&pool)
        .await?;
        assert_eq!(inserted.rows_affected(), 1, "reverse relationship fixture");
        for (child, parent, scope) in [
            (&d, &b, b"one".as_slice()),
            (&d, &b, b"two".as_slice()),
            (&b, &a, b"one".as_slice()),
            (&c, &a, b"one".as_slice()),
            (&a, &a, b"one".as_slice()),
        ] {
            sqlx::query(
                "INSERT INTO inventory.resource_parents \
                 (parent_account,parent_region,parent_kind,parent_id,\
                  child_account,child_region,child_kind,child_id,scope_key) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            )
            .bind(&parent.account)
            .bind(&parent.region)
            .bind(&parent.kind)
            .bind(&parent.id)
            .bind(&child.account)
            .bind(&child.region)
            .bind(&child.kind)
            .bind(&child.id)
            .bind(scope)
            .execute(&pool)
            .await?;
        }
        pool.close().await;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: deployed_unless_hidden,
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        snapshot(&worker).await?;
        let (estate, error) = estate(&worker).await?;
        assert_eq!(error, None);
        let mut edges: Vec<_> = estate
            .edges
            .iter()
            .map(|edge| {
                let (from, to) = (edge.from.as_str(), edge.to.as_str());
                (from.min(to), from.max(to), edge.label.as_str())
            })
            .collect();
        let a = graph_node_key(&a)?;
        let b = graph_node_key(&b)?;
        let d = graph_node_key(&d)?;
        let (a, b, d) = (a.as_str(), b.as_str(), d.as_str());
        let mut expected = [
            (a.min(b), a.max(b), "references"),
            (d.min(b), d.max(b), "IN"),
        ];
        edges.sort_unstable();
        expected.sort_unstable();
        assert_eq!(edges, expected);
        assert!(!estate.edges_truncated);
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_record_rewritten_from_excluded_to_deployed_with_the_same_count_when_refreshed_then_its_row_appears()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("c", "hidden")],
                &[],
                1,
            )
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: deployed_unless_hidden,
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (_, listed, total) = snapshot(&worker).await?;
        assert_eq!(total, 1);
        assert_eq!(
            listed.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            ["shared"]
        );
        let rewritten = fixture
            .commit(
                "rewrite",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("c", "shown")],
                &[],
                2,
            )
            .await?;
        worker.refresh(Filter::default())?;
        match fixtures::await_event(&worker, true).await? {
            WorkerEvent::Snapshot {
                counts,
                rows,
                total,
                error,
                ..
            } => {
                assert_eq!(error, None);
                assert_eq!((counts.resources, total), (2, 2));
                let mut expected = rewritten;
                expected.sort_by(|left, right| left.id.cmp(&right.id));
                assert_eq!(rows, expected);
            }
            other => return Err(format!("expected the refreshed snapshot, got {other:?}").into()),
        }
        drop(worker);
        fixture.finish().await
    })
}

fn start(fixture: &Fixture, deployment: DeploymentRule) -> DataWorker {
    DataWorker::start(
        WorkerConfig {
            database: Some(fixture.url().to_owned()),
            deployment,
            ..WorkerConfig::default()
        },
        SignalToUI::default(),
    )
}

async fn seed(fixture: &Fixture) -> TestResult<Vec<Row>> {
    fixture
        .commit(
            "seed",
            ACCOUNT,
            REGION,
            &[("shared", "root"), ("b", "neighbor")],
            &[],
            1,
        )
        .await
}

/// Replaces the reviewed catalog with bytes that verify against their digest
/// but are not a catalog.
async fn replace_catalog_with_garbage(fixture: &Fixture) -> TestResult {
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    sqlx::query(
        "UPDATE inventory.metadata SET value=CASE key \
           WHEN 'reviewed_catalog' THEN '\\x00ff'::bytea \
           ELSE sha256('\\x00ff'::bytea) END \
         WHERE key IN ('reviewed_catalog','catalog_digest')",
    )
    .execute(&pool)
    .await?;
    pool.close().await;
    Ok(())
}

async fn assert_nothing_shown(worker: &DataWorker, message: &str) -> TestResult {
    let (counts, rows, total) = snapshot(worker).await?;
    assert_eq!((counts, rows, total), (Counts::default(), Vec::new(), 0));
    let (estate, error) = estate(worker).await?;
    assert_eq!(estate, Estate::default());
    assert_eq!(error.as_deref(), Some(message));
    Ok(())
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_no_reviewed_catalog_when_worker_starts_then_nothing_is_listed_and_the_estate_says_why()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed(&fixture).await?;
        let pool = sqlx::PgPool::connect(fixture.url()).await?;
        sqlx::query("DELETE FROM inventory.metadata WHERE key='reviewed_catalog'")
            .execute(&pool)
            .await?;
        pool.close().await;
        let worker = start(&fixture, deployed_unless_hidden);
        assert_nothing_shown(&worker, crate::worker::estate::NO_CATALOG).await?;
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_an_unreadable_reviewed_catalog_when_worker_starts_then_nothing_is_listed_and_the_estate_says_why()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed(&fixture).await?;
        replace_catalog_with_garbage(&fixture).await?;
        let worker = start(&fixture, deployed_unless_hidden);
        assert_nothing_shown(&worker, crate::worker::estate::UNREADABLE_CATALOG).await?;
        drop(worker);
        fixture.finish().await
    })
}

/// Fails to read any record whose stored name is `broken`; deploys the rest.
fn deployed_unless_broken(
    stored: inventory_deployment::Stored<'_>,
    _catalog: inventory_core::catalog::Catalog<'_>,
    _evidence: &inventory_deployment::Evidence,
) -> Result<inventory_deployment::Deployment, inventory_deployment::ClassifyError> {
    if stored.record.windows(6).any(|window| window == b"broken") {
        return match inventory_core::catalog::Catalog::borrow(&[]) {
            Err(error) => Err(error.into()),
            Ok(_) => Ok(inventory_deployment::Deployment::Unclassified),
        };
    }
    Ok(inventory_deployment::Deployment::Deployed)
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_record_the_rule_cannot_read_when_estate_is_built_then_it_is_counted_unreadable_and_not_listed()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("c", "broken")],
                &[],
                1,
            )
            .await?;
        let worker = start(&fixture, deployed_unless_broken);
        let (_, listed, total) = snapshot(&worker).await?;
        assert_eq!(total, 1);
        assert_eq!(
            listed.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            ["shared"]
        );
        let (estate, error) = estate(&worker).await?;
        assert_eq!(error, None);
        assert_eq!(
            (
                estate.nodes.len(),
                estate.excluded,
                estate.unclassified,
                estate.unreadable
            ),
            (1, 0, 0, 1)
        );
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_only_the_reviewed_catalog_changed_when_refreshed_then_the_inventory_is_reclassified()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed(&fixture).await?;
        let worker = start(&fixture, deployed_unless_hidden);
        let (_, _, total) = snapshot(&worker).await?;
        assert_eq!(total, 2);
        let (estate_before, error) = estate(&worker).await?;
        assert_eq!((estate_before.nodes.len(), error), (2, None));
        replace_catalog_with_garbage(&fixture).await?;
        worker.refresh(Filter::default())?;
        assert_nothing_shown(&worker, crate::worker::estate::UNREADABLE_CATALOG).await?;
        drop(worker);
        fixture.finish().await
    })
}

static SLOW_ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// How long the first classification stalls on its last record.
const STALL: Duration = Duration::from_millis(2_500);

/// Deploys every record; the first time it reads the last record (`shared`,
/// after `b`), it stalls past the classify timeout so the refresh is abandoned
/// after classification, while rows and the estate map are being read.
fn deployed_after_one_stall(
    stored: inventory_deployment::Stored<'_>,
    _catalog: inventory_core::catalog::Catalog<'_>,
    _evidence: &inventory_deployment::Evidence,
) -> Result<inventory_deployment::Deployment, inventory_deployment::ClassifyError> {
    if stored.id == "shared" && !SLOW_ONCE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(STALL);
    }
    Ok(inventory_deployment::Deployment::Deployed)
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_refresh_abandoned_after_classifying_when_refreshed_again_then_the_estate_map_is_still_sent()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed(&fixture).await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: deployed_after_one_stall,
                timeouts: crate::worker::RefreshTimeouts {
                    refresh: Duration::from_secs(10),
                    classify: Duration::from_secs(2),
                },
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        match fixtures::await_event(&worker, true).await? {
            WorkerEvent::Snapshot { rows, error, .. } => {
                assert!(rows.is_empty());
                let error = error.unwrap_or_default();
                assert!(error.contains("timed out"), "unexpected error: {error}");
            }
            other => return Err(format!("expected the timed-out snapshot, got {other:?}").into()),
        }
        assert!(worker.test_estate()?.is_none());
        worker.refresh(Filter::default())?;
        let (_, _, total) = snapshot(&worker).await?;
        assert_eq!(total, 2);
        let (estate, error) = estate(&worker).await?;
        assert_eq!((estate.nodes.len(), error), (2, None));
        drop(worker);
        fixture.finish().await
    })
}
