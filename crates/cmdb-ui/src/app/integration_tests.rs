use super::super::*;
use crate::data::{Graph, Row};
use crate::worker::DEFAULT_GRAPH_LIMITS;
use crate::worker::tests::isolation::supervised;
use crate::worker::tests::real::fixtures::everything_deployed;
use crate::worker::tests::real::fixtures::{
    self, ACCOUNT, Fixture, KIND, NativeGraph, REGION, TestResult, falkor_available,
};
use crate::worker::tests::support::{self, BlockedGraph, QueuedWorker};
use inventory_core::inventory::{Tag, TagCoverage, TagObservation};
use std::time::{Duration, Instant};

#[path = "integration_tests/lifecycle.rs"]
mod lifecycle;

#[path = "integration_tests/table.rs"]
mod table;

fn runtime() -> TestResult<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?)
}

fn app() -> TestResult<(Cx, App)> {
    let mut cx = Cx::new(Box::new(|_, _| {}));
    let app = cx.with_vm(|vm| {
        vm.capture_errors();
        let value = <App as AppMain>::script_mod(vm);
        let mut app = App::script_from_value(vm, value);
        <App as AppMain>::after_new_from_script(vm, &mut app);
        app
    });
    let errors = cx.with_vm(|vm| vm.take_errors());
    assert!(
        errors.is_empty(),
        "real application widget tree: {errors:?}"
    );
    assert!(app.table(&mut cx).borrow::<ResourceTable>().is_some());
    Ok((cx, app))
}

fn status(app: &App, cx: &mut Cx) -> String {
    app.table(cx)
        .borrow::<ResourceTable>()
        .map_or_else(String::new, |table| table.status_line())
}

fn selected(app: &App, cx: &mut Cx) -> Option<Row> {
    app.table(cx)
        .borrow::<ResourceTable>()
        .and_then(|table| table.selected_row())
}

fn graph(app: &App, cx: &mut Cx) -> Graph {
    app.table(cx)
        .borrow::<ResourceTable>()
        .map_or_else(Graph::default, |table| table.graph())
}

fn wait_for(app: &mut App, cx: &mut Cx, predicate: impl Fn(&App, &mut Cx) -> bool) -> TestResult {
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(5))
        .ok_or("deadline overflow")?;
    for _ in 0..20_000_000 {
        app.handle_event(cx, &Event::Signal);
        if predicate(app, cx)
            && app
                .worker
                .as_ref()
                .is_none_or(DataWorker::test_commands_consumed)
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::yield_now();
    }
    Err(format!("App completion deadline: {}", status(app, cx)).into())
}

fn wait_for_condition(
    app: &mut App,
    cx: &mut Cx,
    predicate: impl Fn(&App, &mut Cx) -> bool,
) -> TestResult {
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(5))
        .ok_or("deadline overflow")?;
    for _ in 0..20_000_000 {
        app.handle_event(cx, &Event::Signal);
        if predicate(app, cx) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::yield_now();
    }
    Err(format!("App condition deadline: {}", status(app, cx)).into())
}

fn text_action(app: &mut App, cx: &mut Cx, path: &[LiveId], value: &str) {
    let input = app.ui.text_input(cx, path);
    input.set_text(cx, value);
    let actions = cx.capture_actions(|cx| {
        cx.widget_action(input.widget_uid(), TextInputAction::Changed(value.into()))
    });
    app.handle_event(cx, &Event::Actions(actions));
}

fn exact_action(app: &mut App, cx: &mut Cx, active: bool) {
    let input = app.ui.check_box(cx, ids!(tag_value_exact));
    input.set_active(cx, active, Animate::No);
    let actions = cx
        .capture_actions(|cx| cx.widget_action(input.widget_uid(), CheckBoxAction::Change(active)));
    app.handle_event(cx, &Event::Actions(actions));
}

fn graph_action(app: &mut App, cx: &mut Cx, key: &str) {
    let uid = app.ui.widget(cx, ids!(dag)).widget_uid();
    let actions = cx.capture_actions(|cx| {
        cx.widget_action(
            uid,
            crate::dag::widget::DagSelectAction {
                id: Some(key.into()),
            },
        )
    });
    app.handle_event(cx, &Event::Actions(actions));
}

fn shutdown(app: &mut App, cx: &mut Cx) {
    app.handle_event(cx, &Event::Shutdown);
    assert!(app.worker.is_none());
    assert!(app.completion_poll.is_empty());
    assert!(app.shutting_down);
}

fn with_gated_worker(app: &mut App, action: impl FnOnce(&mut App)) {
    // The test worker requires a snapshot to be consumed before each subsequent refresh.
    // Isolate each action so the worker can accept a command without starting any backend.
    let QueuedWorker { worker, start } = support::queued(WorkerConfig::default(), 1, 64);
    app.worker = Some(worker);
    action(app);
    drop(start);
    drop(app.worker.take());
}

#[test]
fn facet_chips_and_exact_inputs_use_the_displayed_facet() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        // Row "c" shares account-b/region-b but brings its own kind, so the
        // account and region rails mix counts (2 and 1) while kinds stay at 1.
        let rows = ["a", "b", "c"]
            .map(|id| Row {
                account: format!("account-{}", if id == "c" { "b" } else { id }),
                region: format!("region-{}", if id == "c" { "b" } else { id }),
                kind: format!("kind-{id}"),
                id: id.into(),
                name: id.into(),
                key: id.into(),
                record_bytes: None,
                content_hash: None,
                first_seen_ms: None,
                last_changed_ms: None,
                tags: Vec::new(),
                tags_truncated: false,
                tag_observation: None,
            })
            .into();
        let table_widget = app.table(&mut cx);
        table_widget
            .borrow_mut::<ResourceTable>()
            .ok_or("missing inventory table")?
            .apply_snapshot(
                &mut cx,
                crate::data::Counts::default(),
                rows,
                3,
                false,
                None,
            );
        app.refresh(&mut cx);

        let chips = [
            (ids!(staging_button), ids!(staging_mark), "account-a"),
            (ids!(euwest_button), ids!(euwest_mark), "region-a"),
            (ids!(s3_button), ids!(s3_mark), "kind-b"),
        ];
        // Unfiltered: each chip shows how many loaded rows carry its value.
        // The rail ranks values by count, so the two-row values take the
        // first slot and the count follows the value through that ordering.
        for (button, label, count) in [
            (ids!(prod_button), "account-b", 2),
            (ids!(staging_button), "account-a", 1),
            (ids!(useast_button), "region-b", 2),
            (ids!(euwest_button), "region-a", 1),
            (ids!(ec2_button), "kind-a", 1),
            (ids!(s3_button), "kind-b", 1),
            (ids!(rds_button), "kind-c", 1),
        ] {
            assert_eq!(
                app.ui.widget(&mut cx, button).text(),
                format!("{label} · {count}")
            );
        }
        for (button, mark, label) in chips {
            assert!(!app.ui.widget(&mut cx, mark).visible());
            let chip = app.ui.widget(&mut cx, button);
            let actions = cx.capture_actions(|cx| {
                cx.widget_action(chip.widget_uid(), ButtonAction::Clicked(Default::default()))
            });
            with_gated_worker(&mut app, {
                let cx = &mut cx;
                move |app| app.handle_event(cx, &Event::Actions(actions))
            });
            assert!(app.ui.widget(&mut cx, mark).visible(), "{label}");
            // A facet filter makes the loaded rows a subset, so every rail
            // drops its counts, not only the rail that was filtered.
            assert_eq!(app.ui.widget(&mut cx, button).text(), label);
            for (other, _, other_label) in chips {
                assert_eq!(app.ui.widget(&mut cx, other).text(), other_label);
            }
        }
        assert_eq!(
            app.filter(&mut cx),
            Filter {
                account: Some("account-a".into()),
                region: Some("region-a".into()),
                kind: Some("kind-b".into()),
                ..Filter::default()
            }
        );
        assert!(!app.ui.widget(&mut cx, ids!(sandbox_button)).visible());

        with_gated_worker(&mut app, |app| {
            text_action(app, &mut cx, ids!(region_filter_input), "  region-a ");
        });
        assert_eq!(app.filter(&mut cx).region.as_deref(), Some("region-a"));
        assert!(!app.ui.widget(&mut cx, ids!(useast_mark)).visible());
        assert!(app.ui.widget(&mut cx, ids!(euwest_mark)).visible());
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
fn graph_pane_sync_preserves_selection_counts_and_offline_status() -> TestResult {
    supervised(|| {
        let (mut cx, app) = app()?;
        let row = Row {
            account: ACCOUNT.into(),
            region: REGION.into(),
            kind: KIND.into(),
            id: "fixture".into(),
            name: "fixture".into(),
            key: "fixture-key".into(),
            record_bytes: None,
            content_hash: None,
            first_seen_ms: None,
            last_changed_ms: None,
            tags: Vec::new(),
            tags_truncated: false,
            tag_observation: None,
        };
        let key = row.key.clone();
        let table = app.table(&mut cx);
        {
            let mut state = table.borrow_mut::<ResourceTable>().ok_or("missing table")?;
            assert!(state.apply_selection_result(&mut cx, row.clone(), Ok(())));
            let graph = Graph {
                nodes: vec![row],
                ..Graph::default()
            };
            assert!(state.apply_graph(&mut cx, graph, None));
        }
        crate::graph_view::sync(&app.ui, &mut cx, "PostgreSQL", None, Default::default());
        let dag = app.ui.widget(&mut cx, ids!(dag));
        {
            let state = dag
                .borrow::<crate::dag::widget::DagView>()
                .ok_or("missing DAG")?;
            assert_eq!(state.selected_id(), Some(key.as_str()));
            assert_eq!(state.node_count(), 4);
            assert_eq!(state.edge_count(), 3);
        }
        let counts = app.ui.label(&mut cx, ids!(graph_counts));
        assert!(
            counts
                .text()
                .starts_with("PostgreSQL · 1 node · 0 relationships")
        );
        {
            let mut state = table.borrow_mut::<ResourceTable>().ok_or("missing table")?;
            assert!(state.clear_selection(&mut cx));
            assert!(state.apply_graph(
                &mut cx,
                Graph::default(),
                Some("fixture graph outage".into()),
            ));
        }
        crate::graph_view::sync(&app.ui, &mut cx, "PostgreSQL", None, Default::default());
        assert_eq!(
            counts.text(),
            "PostgreSQL · Graph offline · fixture graph outage"
        );
        let state = dag
            .borrow::<crate::dag::widget::DagView>()
            .ok_or("missing DAG")?;
        assert_eq!(state.selected_id(), None);
        assert_eq!(state.node_count(), 0);
        Ok(())
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_inventory_over_two_pages_when_viewer_opens_then_table_loads_all_rows_without_actions()
-> TestResult {
    supervised(|| {
        let runtime = runtime()?;
        let fixture = runtime.block_on(Fixture::new())?;
        let ids = (0..1001)
            .map(|i| format!("item-{i:04}"))
            .collect::<Vec<_>>();
        let rows = ids
            .iter()
            .map(|id| (id.as_str(), id.as_str()))
            .collect::<Vec<_>>();
        runtime.block_on(fixture.commit("seed", ACCOUNT, REGION, &rows, &[], 1))?;
        let last = fixtures::digest(&fixtures::node(ACCOUNT, REGION, KIND, "item-1000"))?;
        let (mut cx, mut app) = app()?;
        app.worker = Some(fixture.worker(None));
        wait_for(&mut app, &mut cx, |app, cx| {
            app.ui.label(cx, ids!(table_status)).text() == "1,001 deployed"
        })?;
        assert!(matches!(app.view_mode, ViewMode::Table));
        assert_eq!(
            app.table(&mut cx)
                .borrow::<ResourceTable>()
                .and_then(|table| table.row_for_id(&last))
                .map(|row| row.id),
            Some("item-1000".into())
        );
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_row_deleted_between_pages_when_viewer_auto_pages_then_it_reaches_the_last_cursor()
-> TestResult {
    supervised(|| {
        let runtime = runtime()?;
        let fixture = runtime.block_on(Fixture::new())?;
        let ids: Vec<_> = (0..1001).map(|i| format!("item-{i:04}")).collect();
        let rows: Vec<_> = ids.iter().map(|id| (id.as_str(), id.as_str())).collect();
        runtime.block_on(fixture.commit("seed", ACCOUNT, REGION, &rows, &[], 1))?;
        let (mut cx, mut app) = app()?;
        let worker = fixture.worker(None);
        let initial = runtime.block_on(fixtures::await_event(&worker, true))?;
        assert!(matches!(
            &initial,
            WorkerEvent::Snapshot { rows, total: 1001, has_more: true, error: None, .. }
                if rows.len() == 500
        ));
        // Delete from the already-read slice before its continuation is requested.
        runtime.block_on(async {
            let writer = sqlx::PgPool::connect(fixture.url()).await?;
            let deleted = sqlx::query("DELETE FROM inventory.resources WHERE id='item-0000'")
                .execute(&writer)
                .await?;
            assert_eq!(deleted.rows_affected(), 1);
            writer.close().await;
            Ok::<_, sqlx::Error>(())
        })?;
        app.worker = Some(worker);
        app.apply_worker_event(&mut cx, initial);
        wait_for(&mut app, &mut cx, |app, cx| {
            status(app, cx) == "1,001 deployed"
        })?;
        let last = fixtures::digest(&fixtures::node(ACCOUNT, REGION, KIND, "item-1000"))?;
        assert_eq!(
            app.table(&mut cx)
                .borrow::<ResourceTable>()
                .and_then(|table| table.row_for_id(&last))
                .map(|row| row.id),
            Some("item-1000".into())
        );
        shutdown(&mut app, &mut cx);
        runtime.block_on(fixture.finish())
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_tag_input_actions_when_real_app_filters_then_exact_empty_and_key_only_have_distinct_results()
-> TestResult {
    supervised(|| {
        let runtime = runtime()?;
        let fixture = runtime.block_on(Fixture::new())?;
        let tagged = |id, value| -> TestResult<TagObservation> {
            Ok(TagObservation::new(
                fixtures::key(&fixtures::node(ACCOUNT, REGION, KIND, id))?,
                TagCoverage::Complete,
                vec![Tag::new("owner", value)?],
            )?)
        };
        let expected = runtime.block_on(fixture.commit_tagged(
            "seed",
            (ACCOUNT, REGION),
            &[
                ("shared", "empty-owner"),
                ("b", "nonempty-owner"),
                ("c", "untagged"),
            ],
            &[],
            vec![tagged("shared", "")?, tagged("b", "team")?],
            1,
        ))?;
        let (mut cx, mut app) = app()?;
        app.worker = Some(fixture.worker(None));
        wait_for(&mut app, &mut cx, |app, cx| status(app, cx) == "3 deployed")?;
        text_action(&mut app, &mut cx, ids!(tag_key_input), "owner");
        assert_eq!(status(&app, &mut cx), "Loading inventory…");
        assert_eq!(
            app.filter(&mut cx).tag,
            Some(inventory_read::model::TagFilter {
                key: "owner".into(),
                value: None
            })
        );
        wait_for(&mut app, &mut cx, |app, cx| {
            status(app, cx) == "2 of 3 deployed"
        })?;
        exact_action(&mut app, &mut cx, true);
        assert_eq!(status(&app, &mut cx), "Loading inventory…");
        wait_for(&mut app, &mut cx, |app, cx| {
            status(app, cx) == "1 of 3 deployed"
        })?;
        assert_eq!(
            app.filter(&mut cx).tag,
            Some(inventory_read::model::TagFilter {
                key: "owner".into(),
                value: Some(String::new())
            })
        );
        assert_eq!(
            selected(&app, &mut cx),
            expected.iter().find(|row| row.id == "shared").cloned()
        );
        assert_eq!(app.ui.text_input(&cx, ids!(tag_key_input)).text(), "owner");
        assert_eq!(app.ui.text_input(&cx, ids!(tag_value_input)).text(), "");
        assert!(app.ui.check_box(&cx, ids!(tag_value_exact)).active(&cx));
        assert_eq!(
            app.ui.label(&cx, ids!(table_status)).text(),
            "1 of 3 deployed"
        );
        text_action(&mut app, &mut cx, ids!(tag_value_input), "team");
        wait_for(&mut app, &mut cx, |app, cx| {
            selected(app, cx).is_some_and(|row| row.id == "b")
                && status(app, cx) == "1 of 3 deployed"
        })?;
        assert_eq!(
            selected(&app, &mut cx),
            expected.iter().find(|row| row.id == "b").cloned()
        );
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL and FalkorDB"]
fn given_real_native_graph_when_app_receives_resource_action_then_selected_root_and_metadata_change()
-> TestResult {
    supervised(|| {
        let runtime = runtime()?;
        if !runtime.block_on(falkor_available())? {
            return Ok(());
        }
        let fixture = runtime.block_on(Fixture::new())?;
        let expected = runtime.block_on(fixture.commit(
            "seed",
            ACCOUNT,
            REGION,
            &[("shared", "root"), ("b", "neighbor")],
            &[],
            1,
        ))?;
        let neighbor = fixtures::node(ACCOUNT, REGION, KIND, "b");
        let edge = fixtures::edge(&fixtures::root(), &neighbor, "references", "model");
        let native = runtime.block_on(NativeGraph::new(std::slice::from_ref(&edge)))?;
        let result: TestResult = (|| {
            let (mut cx, mut app) = app()?;
            app.worker = Some(fixture.worker(Some(&native)));
            wait_for(&mut app, &mut cx, |app, cx| graph(app, cx).edges.len() == 1)?;
            let root_key = fixtures::digest(&fixtures::root())?;
            graph_action(&mut app, &mut cx, &root_key);
            wait_for(&mut app, &mut cx, |app, cx| {
                graph(app, cx).tag_root.as_deref() == Some(root_key.as_str())
            })?;
            assert_eq!(
                selected(&app, &mut cx),
                expected.iter().find(|row| row.id == "shared").cloned()
            );
            let neighbor_key = fixtures::digest(&neighbor)?;
            graph_action(&mut app, &mut cx, &neighbor_key);
            wait_for(&mut app, &mut cx, |app, cx| {
                graph(app, cx).tag_root.as_deref() == Some(neighbor_key.as_str())
            })?;
            assert_eq!(
                selected(&app, &mut cx),
                expected.iter().find(|row| row.id == "b").cloned()
            );
            fixtures::assert_edges(&graph(&app, &mut cx), &[edge])?;
            shutdown(&mut app, &mut cx);
            Ok(())
        })();
        let cleanup = runtime.block_on(native.delete());
        result?;
        cleanup
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_saturated_real_intake_when_app_rejects_actions_then_inputs_selection_and_accepted_output_survive()
-> TestResult {
    supervised(|| {
        let runtime = runtime()?;
        let fixture = runtime.block_on(Fixture::new())?;
        let expected = runtime.block_on(fixture.commit(
            "seed",
            ACCOUNT,
            REGION,
            &[("shared", "accepted-root"), ("b", "accepted-neighbor")],
            &[],
            1,
        ))?;
        let (mut cx, mut app) = app()?;
        app.worker = Some(fixture.worker(None));
        wait_for(&mut app, &mut cx, |app, cx| status(app, cx) == "2 deployed")?;
        let previous = selected(&app, &mut cx).ok_or("initial selection missing")?;
        let previous_graph = graph(&app, &mut cx);
        let QueuedWorker { worker, start } = support::queued(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                graph_limits: DEFAULT_GRAPH_LIMITS,
                deployment: everything_deployed,
                ..WorkerConfig::default()
            },
            1,
            64,
        );
        app.worker = Some(worker);
        text_action(&mut app, &mut cx, ids!(search_input), "accepted");
        assert_eq!(status(&app, &mut cx), "Loading inventory…");
        let accepted = app.filter(&mut cx);
        text_action(&mut app, &mut cx, ids!(tag_key_input), "rejected-key");
        assert_eq!(app.filter(&mut cx), accepted);
        assert_eq!(app.ui.text_input(&cx, ids!(tag_key_input)).text(), "");
        assert_eq!(
            app.ui.text_input(&cx, ids!(search_input)).text(),
            "accepted"
        );
        assert!(!app.ui.check_box(&cx, ids!(tag_value_exact)).active(&cx));
        assert_eq!(
            status(&app, &mut cx),
            "Database error · inventory worker queue is full"
        );
        let rejected = expected
            .iter()
            .find(|row| row.key != previous.key)
            .ok_or("second row missing")?;
        graph_action(&mut app, &mut cx, &rejected.key);
        assert_eq!(selected(&app, &mut cx), Some(previous));
        assert_eq!(graph(&app, &mut cx), previous_graph);
        start.send(())?;
        wait_for(&mut app, &mut cx, |app, cx| {
            status(app, cx) == "2 of 2 deployed"
        })?;
        assert_eq!(app.filter(&mut cx), accepted);
        assert_eq!(
            app.table(&mut cx)
                .borrow::<ResourceTable>()
                .map(|table| table.visible_len()),
            Some(2)
        );
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
fn given_failed_startup_with_accepted_filter_when_app_drains_then_unrevisioned_error_is_terminal()
-> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let QueuedWorker { worker, start } = support::queued(WorkerConfig::default(), 2, 64);
        app.worker = Some(worker);
        text_action(&mut app, &mut cx, ids!(search_input), "recovered");
        assert_eq!(status(&app, &mut cx), "Loading inventory…");
        start.send(())?;
        wait_for(&mut app, &mut cx, |app, cx| {
            status(app, cx) == "Database error · missing --database URL"
        })?;
        assert!(app.retry_worker);
        assert_eq!(selected(&app, &mut cx), None);
        assert!(graph(&app, &mut cx).nodes.is_empty());
        assert_eq!(
            app.table(&mut cx)
                .borrow::<ResourceTable>()
                .map(|table| table.graph_status()),
            Some("Graph offline · database unavailable · missing --database URL".into())
        );
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_live_app_blocked_query_when_shutdown_event_arrives_then_worker_joins_and_timer_stops_without_app_drop()
-> TestResult {
    supervised(|| {
        let runtime = runtime()?;
        let fixture = runtime.block_on(Fixture::new())?;
        runtime.block_on(fixture.commit("seed", ACCOUNT, REGION, &[("shared", "root")], &[], 1))?;
        let peer = BlockedGraph::start()?;
        let (mut cx, mut app) = app()?;
        app.start_worker_with_config(&mut cx, peer.config(fixture.url()));
        assert!(!app.completion_poll.is_empty());
        wait_for_condition(&mut app, &mut cx, |app, cx| selected(app, cx).is_some())?;
        peer.await_query()?;
        let started = Instant::now();
        shutdown(&mut app, &mut cx);
        assert!(started.elapsed() < Duration::from_secs(2));
        peer.finish()?;
        app.handle_event(&mut cx, &Event::Signal);
        app.handle_event(&mut cx, &Event::Startup);
        text_action(&mut app, &mut cx, ids!(search_input), "after close");
        assert!(app.worker.is_none());
        assert!(app.completion_poll.is_empty());
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_live_app_with_blocked_output_when_shutdown_event_arrives_then_timer_and_real_worker_close()
-> TestResult {
    supervised(|| {
        let runtime = runtime()?;
        let fixture = runtime.block_on(Fixture::new())?;
        runtime.block_on(fixture.commit("seed", ACCOUNT, REGION, &[("shared", "root")], &[], 1))?;
        let (mut cx, mut app) = app()?;
        let worker = support::queued(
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
        support::receive_startup_graph(&worker)?;
        app.worker = Some(worker);
        app.completion_poll = cx.start_interval(0.05);
        assert!(!app.completion_poll.is_empty());
        let started = Instant::now();
        shutdown(&mut app, &mut cx);
        assert!(started.elapsed() < Duration::from_secs(2));
        app.handle_event(&mut cx, &Event::Signal);
        app.handle_event(&mut cx, &Event::Startup);
        assert!(app.worker.is_none());
        assert!(app.completion_poll.is_empty());
        Ok(())
    })
}

/// A selected row with a loaded record, so the details pane shows real links.
/// Its id differs from its name so a test can tell which one the pane shows.
fn selected_row(app: &mut App, cx: &mut Cx) -> TestResult<Row> {
    let row = Row {
        account: "111111111111".into(),
        region: "eu-west-1".into(),
        kind: "AWS::S3::Bucket".into(),
        id: "bucket-7".into(),
        name: "Bucket seven".into(),
        key: "bucket-7-key".into(),
        record_bytes: Some(4200),
        content_hash: None,
        first_seen_ms: None,
        last_changed_ms: None,
        tags: (0..10)
            .map(|index| inventory_read::model::ResourceTag {
                key: format!("key{index}"),
                value: format!("value{index}"),
            })
            .collect(),
        tags_truncated: false,
        tag_observation: None,
    };
    // No worker is running in this fixture, so apply the selection to the
    // table directly, then let the app render the details pane from it.
    let selected = app
        .table(cx)
        .borrow_mut::<ResourceTable>()
        .ok_or("missing inventory table")?
        .apply_selection_result(cx, row.clone(), Ok(()));
    assert!(selected, "fixture: selection rejected");
    app.refresh(cx);
    assert!(app.ui.view(cx, ids!(detail_body)).visible());
    Ok(row)
}

/// Load rows whose account, region and kinds match the selected row, so the
/// facet rails have chips that a details link can mark as active.
fn load_matching_rows(app: &mut App, cx: &mut Cx, row: &Row) -> TestResult {
    let make = |id: &str, kind: &str| Row {
        account: row.account.clone(),
        region: row.region.clone(),
        kind: kind.into(),
        id: id.into(),
        name: id.into(),
        key: format!("{id}-key"),
        record_bytes: None,
        content_hash: None,
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    };
    let rows = vec![
        make("table-1", "AWS::DynamoDB::Table"),
        make("bucket-7", "AWS::S3::Bucket"),
        make("bucket-8", "AWS::S3::Bucket"),
    ];
    app.table(cx)
        .borrow_mut::<ResourceTable>()
        .ok_or("missing inventory table")?
        .apply_snapshot(cx, crate::data::Counts::default(), rows, 3, false, None);
    app.refresh(cx);
    // The loaded page contains the selected key, so the selection survives it
    // and the details pane still shows the same row.
    assert_eq!(
        selected(app, cx).map(|selected| selected.key).as_deref(),
        Some(row.key.as_str())
    );
    assert!(
        app.ui.view(cx, ids!(detail_body)).visible(),
        "fixture: details pane closed"
    );
    Ok(())
}

fn click(app: &mut App, cx: &mut Cx, path: &[LiveId]) {
    let button = app.ui.button(cx, path);
    let actions = cx.capture_actions(|cx| {
        cx.widget_action(
            button.widget_uid(),
            ButtonAction::Clicked(Default::default()),
        )
    });
    with_gated_worker(app, |app| app.handle_event(cx, &Event::Actions(actions)));
}

/// Select a different row through the app's own selection path, and check
/// that the selection landed on that row.
fn switch_selection(app: &mut App, cx: &mut Cx, row: Row) {
    let key = row.key.clone();
    with_gated_worker(app, |app| {
        assert!(app.request_selection(cx, row));
    });
    assert_eq!(
        selected(app, cx).map(|selected| selected.key).as_deref(),
        Some(key.as_str()),
        "selection did not move to the requested row"
    );
}

#[test]
fn detail_links_filter_the_rail_and_leave_other_facets_alone() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let selected = selected_row(&mut app, &mut cx)?;
        load_matching_rows(&mut app, &mut cx, &selected)?;

        // The kind link shows the friendly two-part name, and clicking it
        // filters by the underlying kind while account and region stay clear.
        assert_eq!(
            app.ui.button(&mut cx, ids!(detail_kind)).text(),
            "S3 · Bucket"
        );
        click(&mut app, &mut cx, ids!(detail_kind));
        let filter = app.filter(&mut cx);
        assert_eq!(filter.kind.as_deref(), Some("AWS::S3::Bucket"));
        // The other facets stay clear in the filter, in their inputs and in
        // the rail marks, so nothing but the kind rail reads as active.
        assert_eq!(filter.account, None);
        assert_eq!(filter.region, None);
        for input in [ids!(account_filter_input), ids!(region_filter_input)] {
            assert_eq!(app.ui.text_input(&mut cx, input).text(), "");
        }
        for mark in [ids!(prod_mark), ids!(useast_mark)] {
            assert!(!app.ui.widget(&mut cx, mark).visible());
        }
        // The rail's own text input follows, so the chip and the input agree.
        assert_eq!(
            app.ui.text_input(&mut cx, ids!(kind_filter_input)).text(),
            "AWS::S3::Bucket"
        );
        // With two buckets loaded the kind ranks into the first chip slot.
        // The filter is now active, so the chip is marked and shows no count.
        assert_eq!(
            app.ui.button(&mut cx, ids!(ec2_button)).text(),
            "S3 · Bucket"
        );
        assert!(app.ui.widget(&mut cx, ids!(ec2_mark)).visible());

        click(&mut app, &mut cx, ids!(detail_region));
        let filter = app.filter(&mut cx);
        assert_eq!(filter.region.as_deref(), Some("eu-west-1"));
        assert_eq!(filter.kind.as_deref(), Some("AWS::S3::Bucket"));
        assert_eq!(
            app.ui.text_input(&mut cx, ids!(region_filter_input)).text(),
            "eu-west-1"
        );
        assert!(app.ui.widget(&mut cx, ids!(useast_mark)).visible());

        click(&mut app, &mut cx, ids!(detail_account));
        let filter = app.filter(&mut cx);
        assert_eq!(filter.account.as_deref(), Some("111111111111"));
        assert_eq!(filter.region.as_deref(), Some("eu-west-1"));
        assert_eq!(filter.kind.as_deref(), Some("AWS::S3::Bucket"));
        assert_eq!(
            app.ui
                .text_input(&mut cx, ids!(account_filter_input))
                .text(),
            "111111111111"
        );
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
fn copy_id_reports_copied_and_resets_when_the_selection_changes() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        selected_row(&mut app, &mut cx)?;
        // The pane shows the resource id and its name in separate fields, so
        // the id the Copy button acts on is the one shown here.
        assert_eq!(app.ui.label(&mut cx, ids!(detail_id)).text(), "bucket-7");
        assert_eq!(
            app.ui.label(&mut cx, ids!(detail_name)).text(),
            "Bucket seven"
        );
        assert_eq!(
            app.ui.button(&mut cx, ids!(copy_resource_id)).text(),
            "Copy ID"
        );

        click(&mut app, &mut cx, ids!(copy_resource_id));
        assert_eq!(
            app.ui.button(&mut cx, ids!(copy_resource_id)).text(),
            "Copied"
        );
        assert!(!app.copy_feedback.is_empty());
        // The label reverts when the timer this click armed fires.
        let armed = app.copy_feedback.0;

        // Re-selecting the row that is already selected is not a change, so
        // with no worker to accept it the feedback stays where it was.
        let same = selected(&app, &mut cx).ok_or("missing selected row")?;
        assert!(!app.request_selection(&mut cx, same));
        assert_eq!(
            app.ui.button(&mut cx, ids!(copy_resource_id)).text(),
            "Copied"
        );
        assert_eq!(
            app.copy_feedback.0, armed,
            "unchanged selection rearmed the timer"
        );
        // Firing the armed timer reverts the label while the row stays selected.
        app.handle_event(
            &mut cx,
            &Event::Timer(TimerEvent {
                time: Some(1.2),
                timer_id: armed,
            }),
        );
        assert_eq!(
            app.ui.button(&mut cx, ids!(copy_resource_id)).text(),
            "Copy ID"
        );
        assert!(app.copy_feedback.is_empty());
        // Copy again, so the selection change below has live feedback to clear.
        click(&mut app, &mut cx, ids!(copy_resource_id));
        assert_eq!(
            app.ui.button(&mut cx, ids!(copy_resource_id)).text(),
            "Copied"
        );
        let armed = app.copy_feedback.0;

        // Selecting a different resource must not leave "Copied" beside an ID
        // that was never copied.
        let other = Row {
            id: "bucket-8".into(),
            name: "Bucket eight".into(),
            key: "bucket-8-key".into(),
            ..selected(&app, &mut cx).ok_or("missing selected row")?
        };
        switch_selection(&mut app, &mut cx, other);
        assert_eq!(
            app.ui.button(&mut cx, ids!(copy_resource_id)).text(),
            "Copy ID"
        );
        assert!(app.copy_feedback.is_empty());
        // A timer event for the feedback that was just cleared leaves the
        // label alone. Whether the timer itself was stopped is not
        // observable here.
        app.handle_event(
            &mut cx,
            &Event::Timer(TimerEvent {
                time: None,
                timer_id: armed,
            }),
        );
        assert_eq!(
            app.ui.button(&mut cx, ids!(copy_resource_id)).text(),
            "Copy ID"
        );
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
fn show_all_tags_expands_and_collapses_only_the_selected_row() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        let first = selected_row(&mut app, &mut cx)?;
        let collapsed = app.ui.label(&mut cx, ids!(detail_tags)).text();
        assert!(collapsed.contains("\"key7\" = \"value7\""), "{collapsed}");
        assert!(!collapsed.contains("\"key8\""), "{collapsed}");
        assert!(collapsed.contains("… 2 more tags"), "{collapsed}");
        assert_eq!(
            app.ui.button(&mut cx, ids!(detail_all_tags)).text(),
            "Show all tags"
        );

        click(&mut app, &mut cx, ids!(detail_all_tags));
        let expanded = app.ui.label(&mut cx, ids!(detail_tags)).text();
        assert!(expanded.contains("\"key9\" = \"value9\""), "{expanded}");
        assert!(!expanded.contains("more tags"), "{expanded}");
        assert_eq!(
            app.ui.button(&mut cx, ids!(detail_all_tags)).text(),
            "Show fewer tags"
        );

        click(&mut app, &mut cx, ids!(detail_all_tags));
        assert!(
            app.ui
                .label(&mut cx, ids!(detail_tags))
                .text()
                .contains("… 2 more tags")
        );
        assert_eq!(
            app.ui.button(&mut cx, ids!(detail_all_tags)).text(),
            "Show all tags"
        );

        // Expansion belongs to one row. Selecting a different resource, with
        // fewer tags of its own, shows that resource's tags collapsed.
        click(&mut app, &mut cx, ids!(detail_all_tags));
        let second = Row {
            id: "bucket-8".into(),
            name: "Bucket eight".into(),
            key: "bucket-8-key".into(),
            tags: first.tags.iter().take(9).cloned().collect(),
            ..first.clone()
        };
        switch_selection(&mut app, &mut cx, second);
        assert_eq!(app.ui.label(&mut cx, ids!(detail_id)).text(), "bucket-8");
        let moved = app.ui.label(&mut cx, ids!(detail_tags)).text();
        assert!(moved.contains("… 1 more tag"), "{moved}");
        assert!(!moved.contains("… 2 more tags"), "{moved}");
        assert_eq!(
            app.ui.button(&mut cx, ids!(detail_all_tags)).text(),
            "Show all tags"
        );
        // Returning to the first resource shows it expanded again: expansion
        // is remembered per row, not dropped when the selection moves.
        switch_selection(&mut app, &mut cx, first);
        assert_eq!(app.ui.label(&mut cx, ids!(detail_id)).text(), "bucket-7");
        assert!(
            app.ui
                .label(&mut cx, ids!(detail_tags))
                .text()
                .contains("\"key9\" = \"value9\"")
        );
        assert_eq!(
            app.ui.button(&mut cx, ids!(detail_all_tags)).text(),
            "Show fewer tags"
        );
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}

#[test]
fn reduced_motion_toggle_reaches_every_animated_surface() -> TestResult {
    supervised(|| {
        let (mut cx, mut app) = app()?;
        assert!(!app.reduced_motion);
        let toggle = app.ui.check_box(&cx, ids!(motion_toggle));

        // Start a scene fade so the toggle has something to stop.
        app.scene_frame = cx.new_next_frame();

        toggle.set_active(&mut cx, true, Animate::No);
        let actions = cx.capture_actions(|cx| {
            cx.widget_action(toggle.widget_uid(), CheckBoxAction::Change(true))
        });
        app.handle_event(&mut cx, &Event::Actions(actions));

        assert!(app.reduced_motion);
        assert!(
            app.ui
                .widget(&cx, ids!(dag))
                .borrow::<crate::dag::widget::DagView>()
                .is_some_and(|dag| dag.reduced_motion())
        );
        assert!(
            app.ui
                .widget(&cx, ids!(estate_canvas))
                .borrow::<crate::dag::estate::EstateMap>()
                .is_some_and(|map| map.reduced_motion())
        );
        // Turning the toggle on ends the scene fade.
        assert_eq!(app.scene_frame, NextFrame::default());

        // Turning motion back on is not a one-way switch: both surfaces
        // follow the toggle back.
        toggle.set_active(&mut cx, false, Animate::No);
        let actions = cx.capture_actions(|cx| {
            cx.widget_action(toggle.widget_uid(), CheckBoxAction::Change(false))
        });
        app.handle_event(&mut cx, &Event::Actions(actions));
        assert!(!app.reduced_motion);
        assert!(
            !app.ui
                .widget(&cx, ids!(dag))
                .borrow::<crate::dag::widget::DagView>()
                .is_some_and(|dag| dag.reduced_motion())
        );
        assert!(
            !app.ui
                .widget(&cx, ids!(estate_canvas))
                .borrow::<crate::dag::estate::EstateMap>()
                .is_some_and(|map| map.reduced_motion())
        );
        shutdown(&mut app, &mut cx);
        Ok(())
    })
}
