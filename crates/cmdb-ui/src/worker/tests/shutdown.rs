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

use super::isolation::{supervised, supervised_async};
use super::real::fixtures::{ACCOUNT, Fixture, REGION, TestResult, await_event, root, snapshot};
use super::support::{BlockedGraph, close_worker, queued, receive_startup_graph};
use super::*;
use crate::worker::tests::real::fixtures::everything_deployed;
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, PgConnection};

async fn no_open_reader(fixture: &Fixture, stage: &str) -> TestResult {
    let mut observer = PgConnection::connect(fixture.url()).await?;
    let started = std::time::Instant::now();
    let no_open_reader = loop {
        let clear: bool = sqlx::query_scalar(
            "SELECT NOT EXISTS(SELECT 1 FROM pg_catalog.pg_stat_activity \
             WHERE datname=current_database() AND pid<>pg_backend_pid() \
             AND xact_start IS NOT NULL)",
        )
        .fetch_one(&mut observer)
        .await?;
        if clear {
            break true;
        }
        if started.elapsed() >= Duration::from_secs(2) {
            break false;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    observer.close().await?;
    assert!(
        no_open_reader,
        "worker must not retain an open PostgreSQL snapshot {stage}"
    );
    Ok(())
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_real_blocked_graph_query_when_worker_closes_then_query_socket_and_thread_are_released()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit("seed", ACCOUNT, REGION, &[("shared", "retained")], &[], 1)
            .await?;
        let peer = BlockedGraph::start()?;
        let worker = DataWorker::start(peer.config(fixture.url()), SignalToUI::default());
        let (_, rows, _) = snapshot(&worker).await?;
        assert_eq!(rows.first().map(|row| row.name.as_str()), Some("retained"));
        worker.expand(root())?;
        let request = peer.await_query()?;
        assert_eq!(request.first().map(String::as_str), Some("GRAPH.RO_QUERY"));
        assert!(request.get(2).is_some_and(|query| query.contains("MATCH")));
        close_worker(worker)?;
        peer.finish()?;
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_idle_real_worker_with_short_lived_snapshot_when_closed_then_no_reader_survives()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit("seed", ACCOUNT, REGION, &[("shared", "before")], &[], 1)
            .await?;
        let worker = fixture.worker(None);
        let (_, rows, _) = snapshot(&worker).await?;
        assert_eq!(rows.first().map(|row| row.name.as_str()), Some("before"));
        let expected = fixture
            .commit("later", ACCOUNT, REGION, &[("shared", "after")], &[], 2)
            .await?;
        no_open_reader(&fixture, "while idle after a refresh").await?;
        close_worker(worker)?;
        no_open_reader(&fixture, "after the worker closed").await?;
        let fresh = fixture.worker(None);
        assert_eq!(snapshot(&fresh).await?.1, expected);
        close_worker(fresh)?;
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_real_runner_blocked_on_output_when_closed_then_join_and_no_retained_reader_complete()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit("seed", ACCOUNT, REGION, &[("shared", "before")], &[], 1)
            .await?;
        let worker = queued(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                graph_limits: DEFAULT_GRAPH_LIMITS,
                deployment: everything_deployed,
                ..WorkerConfig::default()
            },
            1,
            0,
        )
        .release()?;
        receive_startup_graph(&worker)?;
        no_open_reader(&fixture, "while idle with the startup page undelivered").await?;
        assert!(
            !worker
                .thread
                .as_ref()
                .ok_or("missing worker thread")?
                .is_finished(),
            "worker must remain alive with no receiver for the startup snapshot"
        );
        close_worker(worker)?;
        no_open_reader(&fixture, "after the worker closed").await?;
        fixture.finish().await
    })
}

#[test]
fn given_advanced_revision_when_real_startup_fails_then_both_terminal_events_are_unversioned()
-> TestResult {
    supervised(|| {
        let queued = queued(WorkerConfig::default(), 2, EVENT_CAPACITY);
        queued.worker.refresh(Filter {
            query: "already accepted".into(),
            ..Filter::default()
        })?;
        let worker = queued.release()?;
        let receiver = worker.events.as_ref().ok_or("missing output")?;
        let graph = receiver.recv_timeout(Duration::from_secs(2))?;
        let page = receiver.recv_timeout(Duration::from_secs(2))?;
        assert_eq!((graph.revision, page.revision), (None, None));
        let WorkerEvent::Graph {
            graph: inner_graph,
            error,
        } = graph.event
        else {
            return Err("expected startup graph failure".into());
        };
        assert_eq!(inner_graph, Graph::default());
        assert_eq!(
            error.as_deref(),
            Some("database unavailable · missing --database URL")
        );
        assert_startup_page(page.event, "missing --database URL")?;
        let intake = worker.commands.clone();
        close_worker(worker)?;
        assert!(
            intake.is_closed(),
            "startup failure must close command intake"
        );
        Ok(())
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_missing_schema_when_real_worker_starts_then_database_diagnostic_survives() -> TestResult {
    supervised_async(|| async {
        let database = TestDatabase::create(&admin_url()?).await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(database.url().to_owned()),
                deployment: everything_deployed,
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let event = await_event(&worker, true).await;
        close_worker(worker)?;
        database.finish().await?;
        assert_startup_page(event?, "PostgreSQL inventory schema is missing")
    })
}

fn assert_startup_page(event: WorkerEvent, diagnostic: &str) -> TestResult {
    let WorkerEvent::Snapshot {
        counts,
        rows,
        total,
        has_more,
        error,
    } = event
    else {
        return Err(format!("expected startup snapshot failure: {event:?}").into());
    };
    assert_eq!((counts, rows, total), (Counts::default(), Vec::new(), 0));
    assert!(!has_more);
    assert_eq!(error.as_deref(), Some(diagnostic));
    Ok(())
}
