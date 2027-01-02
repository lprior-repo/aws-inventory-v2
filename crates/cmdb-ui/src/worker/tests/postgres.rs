#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

mod enrichment;
mod isolated;
#[expect(
    dead_code,
    reason = "the UI uses a subset of the shared PostgreSQL fixtures"
)]
#[path = "../../../../inventory-read/tests/postgres_support/mod.rs"]
mod pg;

use super::super::*;
use super::real::fixtures::{NativeGraph, assert_edges, graph, snapshot};
use crate::worker::tests::real::fixtures;
use crate::worker::tests::real::fixtures::everything_deployed;
use pg::TestResult;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_swept_rows_when_worker_refreshes_then_table_counts_and_metadata_are_live()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    let worker = DataWorker::start(
        WorkerConfig {
            database: Some(fixture.url().to_owned()),
            deployment: everything_deployed,
            ..WorkerConfig::default()
        },
        SignalToUI::default(),
    );
    let result: TestResult = async {
        assert_pg_startup(&worker).await?;
        fixture
            .commit(
                "refresh",
                "111111111111",
                "global",
                0,
                &["new", "shared"],
                50,
            )
            .await?;
        worker.refresh(Filter {
            account: Some("111111111111".into()),
            ..Filter::default()
        })?;
        let (counts, rows, total) = snapshot(&worker).await?;
        assert_eq!((counts.resources, total), (5, 3));
        assert_eq!(
            rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            vec!["new", "shared", "shared"]
        );
        assert_eq!(
            rows.first().and_then(|row| row.record_bytes),
            Some(pg::record("new", 50)?.as_bytes().len())
        );
        let created = rows.first().ok_or("missing newly committed row")?;
        assert_eq!(created.first_seen_ms, Some(50));
        assert_eq!(created.last_changed_ms, Some(50));
        assert_eq!(created.tag_observation, None);
        let updated = rows
            .iter()
            .find(|row| row.region == "global" && row.id == "shared")
            .ok_or("missing updated resource")?;
        assert_eq!(updated.first_seen_ms, Some(10));
        assert_eq!(updated.last_changed_ms, Some(50));
        Ok(())
    }
    .await;
    drop(worker);
    fixture.finish().await?;
    result
}

async fn poll_ontology(
    worker: &DataWorker,
) -> Result<crate::ontology::model::OntologyModel, String> {
    for _ in 0..20_000_000 {
        if let Some(model) = drain_ontology_model(worker) {
            return Ok(model);
        }
        tokio::task::yield_now().await;
    }
    Err::<crate::ontology::model::OntologyModel, String>(
        "ontology event poll budget exhausted".to_owned(),
    )
}

fn drain_ontology_model(worker: &DataWorker) -> Option<crate::ontology::model::OntologyModel> {
    for event in worker.drain() {
        if let Some(model) = ontology_event_model(event) {
            return Some(model);
        }
    }
    None
}

fn ontology_event_model(event: WorkerEvent) -> Option<crate::ontology::model::OntologyModel> {
    match event {
        WorkerEvent::Ontology {
            model,
            error: None,
            samples: _,
        } => Some(model),
        _ => None,
    }
}

async fn await_ontology(worker: &DataWorker) -> TestResult<crate::ontology::model::OntologyModel> {
    let waited =
        tokio::time::timeout(std::time::Duration::from_secs(20), poll_ontology(worker)).await;
    waited
        .map_err(|elapsed| Box::new(elapsed) as Box<dyn std::error::Error>)?
        .map_err(|msg| {
            Box::<std::io::Error>::new(std::io::Error::other(msg)) as Box<dyn std::error::Error>
        })
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_self_and_non_self_edges_when_ontology_runs_then_only_non_self_edges_count()
-> TestResult {
    let fixture = fixtures::Fixture::new().await?;
    let worker = fixture.worker(None);
    let result: TestResult = async {
        let root = fixtures::node(
            fixtures::ACCOUNT,
            fixtures::REGION,
            fixtures::KIND,
            "self-ref",
        );
        let peer = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "peer");
        let self_edge = fixtures::edge(&root, &root, "references", "model");
        let peer_edge = fixtures::edge(&root, &peer, "references", "model");
        fixture
            .commit(
                "ontology-self",
                fixtures::ACCOUNT,
                fixtures::REGION,
                &[("self-ref", "Self"), ("peer", "Peer")],
                &[self_edge, peer_edge],
                1,
            )
            .await?;
        worker.ontology(vec![])?;
        let model = await_ontology(&worker).await?;
        let relation = model
            .relations
            .iter()
            .find(|relation| relation.relation == "references")
            .ok_or("the non-self relation is missing from the ontology")?;
        assert_eq!(relation.from_kind, fixtures::KIND);
        assert_eq!(
            relation.to_kind,
            fixtures::KIND,
            "a relation between resources of one kind folds kind onto itself"
        );
        assert_eq!(relation.count, 1, "only the non-self edge is counted");
        assert_eq!(model.edges_scanned, 1);
        Ok(())
    }
    .await;
    drop(worker);
    fixture.finish().await?;
    result
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_no_falkordb_when_expanding_then_direct_inventory_edges_and_metadata_are_shown()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    let worker = DataWorker::start(
        WorkerConfig {
            database: Some(fixture.url().to_owned()),
            deployment: everything_deployed,
            ..WorkerConfig::default()
        },
        SignalToUI::default(),
    );
    let result: TestResult = async {
        let (_, _, _) = snapshot(&worker).await?;
        let root = pg::root();
        worker.expand(root.clone())?;
        let graph = graph(&worker).await?;
        assert!(graph.postgres_fallback);
        assert_edges(
            &graph,
            &[
                pg::edge(
                    &root,
                    &pg::node("111111111111", "us-east-1", 0, "shared"),
                    "replica",
                    "catalog",
                ),
                pg::edge(
                    &root,
                    &pg::node("222222222222", "eu-west-1", 0, "shared"),
                    "replica",
                    "catalog",
                ),
            ],
        )?;
        assert_eq!(graph.nodes.len(), 3);
        assert!(graph.nodes.iter().all(|row| {
            row.record_bytes.is_some()
                && row.content_hash.is_some()
                && row.first_seen_ms.is_some()
                && row.last_changed_ms.is_some()
        }));
        Ok(())
    }
    .await;
    drop(worker);
    fixture.finish().await?;
    result
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_multiple_pages_when_loading_more_then_all_rows_arrive_in_order()
-> TestResult {
    let fixture = pg::Fixture::empty().await?;
    let result = verify_pages(&fixture).await;
    fixture.finish().await?;
    result
}

async fn verify_pages(fixture: &pg::Fixture) -> TestResult {
    const ROWS: usize = 2 * PAGE_LIMIT;
    let ids: Vec<_> = (0..=ROWS).map(|i| format!("image-{i:04}")).collect();
    let borrowed: Vec<_> = ids.iter().map(String::as_str).collect();
    fixture
        .commit("pages", "111111111111", "us-east-1", 0, &borrowed, 10)
        .await?;
    let worker = DataWorker::start(
        WorkerConfig {
            database: Some(fixture.url().to_owned()),
            deployment: everything_deployed,
            ..WorkerConfig::default()
        },
        SignalToUI::default(),
    );
    let expected_total = u64::try_from(ids.len())?;
    let (_, rows, total) = snapshot(&worker).await?;
    assert_eq!(total, expected_total);
    assert_eq!(rows.len(), PAGE_LIMIT);
    let mut actual: Vec<_> = rows.into_iter().map(|row| row.id).collect();
    let receiver = worker
        .events
        .as_ref()
        .ok_or("worker output receiver missing")?;
    for expected in [PAGE_LIMIT, 1] {
        worker.load_more(Filter::default())?;
        let output = std::iter::repeat_with(|| receiver.recv_timeout(Duration::from_secs(3)))
            .find(|output| {
                !matches!(
                    output,
                    Ok(Output {
                        event: WorkerEvent::Estate { .. },
                        ..
                    })
                )
            })
            .ok_or("worker output ended")??;
        let WorkerEvent::PageMore {
            rows: next_rows,
            has_more,
            error: None,
            ..
        } = output.event
        else {
            return Err(format!("unexpected page result: {:?}", output.event).into());
        };
        assert_eq!(has_more, expected == PAGE_LIMIT);
        assert_eq!(next_rows.len(), expected);
        actual.extend(next_rows.into_iter().map(|row| row.id));
    }
    assert_eq!(actual, ids);
    Ok(())
}

async fn assert_pg_startup(worker: &DataWorker) -> TestResult {
    let (counts, rows, total) = snapshot(worker).await?;
    assert_eq!(
        counts,
        Counts {
            accounts: 2,
            regions: 4,
            services: 1,
            resources: 4
        }
    );
    assert_eq!(total, 4);
    assert_eq!(
        rows.iter()
            .map(|row| (
                row.account.as_str(),
                row.region.as_str(),
                row.kind.as_str(),
                row.id.as_str()
            ))
            .collect::<Vec<_>>(),
        vec![
            ("111111111111", "global", "AWS::Example::Kind0", "shared"),
            ("111111111111", "us-east-1", "AWS::Example::Kind0", "shared"),
            ("222222222222", "eu-west-1", "AWS::Example::Kind0", "shared"),
            ("222222222222", "us-west-2", "AWS::Example::Kind1", "shared")
        ]
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and FalkorDB"]
async fn postgres_given_native_graph_when_worker_expands_then_details_come_from_postgres()
-> TestResult {
    let fixture = pg::Fixture::new().await?;
    let root = pg::root();
    let target = pg::node("111111111111", "us-east-1", 0, "shared");
    let edges = vec![pg::edge(&root, &target, "replica", "catalog")];
    let native = NativeGraph::new(&edges).await?;
    let worker = DataWorker::start(
        WorkerConfig {
            database: Some(fixture.url().to_owned()),
            graph_url: Some(native.endpoint.clone()),
            graph_name: Some(native.name.clone()),
            deployment: everything_deployed,
            ..WorkerConfig::default()
        },
        SignalToUI::default(),
    );
    let result: TestResult = async {
        assert_pg_startup_record(&worker, &fixture).await?;
        fixture
            .commit("expand", "111111111111", "global", 0, &["shared"], 70)
            .await?;
        worker
            .expand(root)
            .map_err(|error| format!("expand rejected: {error}"))?;
        let expanded = graph(&worker).await?;
        assert_edges(&expanded, &edges)?;
        let reader = Database::open(fixture.url()).await?;
        let actual = expanded
            .nodes
            .iter()
            .find(|row| row.region == "global")
            .ok_or("missing expanded root")?;
        let stored = reader
            .detail(&pg::root())
            .await?
            .ok_or("missing PostgreSQL root")?;
        assert_eq!(actual, &projection::row_from_resource(&stored)?);
        assert_eq!(stored.record, pg::record("shared", 70)?);
        assert_eq!(expanded.nodes.len(), 2);
        Ok(())
    }
    .await;
    drop(worker);
    native.delete().await?;
    fixture.finish().await?;
    result
}

async fn assert_pg_startup_record(worker: &DataWorker, fixture: &pg::Fixture) -> TestResult {
    let (counts, rows, total) = snapshot(worker).await?;
    assert_eq!((counts.resources, total), (4, 4));
    let actual = rows
        .iter()
        .find(|row| row.region == "global")
        .ok_or("missing startup root")?;
    let reader = Database::open(fixture.url()).await?;
    let stored = reader
        .detail(&pg::root())
        .await?
        .ok_or("missing PostgreSQL startup root")?;
    assert_eq!(stored.record, pg::record("shared", 10)?);
    assert_eq!(actual, &projection::row_from_resource(&stored)?);
    Ok(())
}
