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

#[path = "integration_tests/sql.rs"]
mod sql;
#[path = "integration_tests/table.rs"]
mod table;

#[path = "integration_tests/explorer.rs"]
mod explorer;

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

#[path = "integration_tests/interaction.rs"]
mod interaction;
