use super::*;
use crate::data::Estate;
use crate::worker::projection::graph_node_key;
use fixtures::ui_edge;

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
        assert_eq!(estate.nodes, deployed);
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
fn given_containment_links_when_estate_is_built_then_each_link_between_two_deployed_resources_is_drawn_once()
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
        // d within b twice (two listing scopes); b within a, which a recorded
        // relationship already joins; c is excluded; a within itself.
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
        let edges: Vec<_> = estate
            .edges
            .iter()
            .map(|edge| (edge.from.as_str(), edge.to.as_str(), edge.label.as_str()))
            .collect();
        let relationship = ui_edge(&relationship)?;
        let (d, b) = (graph_node_key(&d)?, graph_node_key(&b)?);
        assert_eq!(
            edges,
            [
                (
                    relationship.from.as_str(),
                    relationship.to.as_str(),
                    "references"
                ),
                (d.as_str(), b.as_str(), "IN"),
            ]
        );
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
