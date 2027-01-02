use super::super::*;
use super::{INSPECTOR_MIN_WIDTH, RAIL_MIN_WIDTH, TopControl, active_top_control, is_active};
use crate::data::{Counts, Estate, Row};
use crate::topology_path::Endpoint;
use crate::worker::tests::support::QueuedWorker;
use crate::worker::tests::{real::fixtures::TestResult, support};
use makepad_widgets::PortalListWidgetRefExt;
use makepad_widgets::makepad_draw::cx_draw::CxDraw;

const ABSENT_DB: &str = "postgres://nobody@127.0.0.1:1/absent";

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
    Ok((cx, app))
}

fn gated(app: &mut App, action: impl FnOnce(&mut App)) {
    let QueuedWorker { worker, start } = support::queued(WorkerConfig::default(), 1, 64);
    app.worker = Some(worker);
    action(app);
    drop(start);
    drop(app.worker.take());
}

fn row(id: &str) -> Row {
    Row {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::Example::Thing".to_owned(),
        id: id.to_owned(),
        name: format!("name-{id}"),
        key: format!("key-{id}"),
        record_bytes: Some(8),
        content_hash: None,
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    }
}

fn endpoint(id: &str) -> Endpoint {
    Endpoint::from(row(id))
}

fn load(app: &mut App, cx: &mut Cx, rows: Vec<Row>) {
    let count = u64::try_from(rows.len()).unwrap_or(u64::MAX);
    if let Some(mut table) = app.table(cx).borrow_mut::<ResourceTable>() {
        table.apply_snapshot(cx, Counts::default(), rows, count, false, None);
    }
}

fn select(app: &mut App, mut cx: &mut Cx, id: &str) {
    gated(app, |item_app| {
        item_app.request_selection(&mut cx, row(id));
    });
}

fn label(app: &App, cx: &mut Cx, path: &[LiveId]) -> String {
    app.ui.label(cx, path).text()
}

fn label_ink(app: &App, cx: &mut Cx, path: &[LiveId]) -> Vec4f {
    app.ui
        .label(cx, path)
        .borrow()
        .map(|label| label.draw_text.color)
        .expect("label is present")
}

fn contrast_ratio(foreground: Vec4f, background: Vec4f) -> f64 {
    fn luminance(color: Vec4f) -> f64 {
        let channel = |value: f32| {
            let converted_value = f64::from(value);
            if converted_value <= 0.04045 {
                converted_value / 12.92
            } else {
                ((converted_value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.x) + 0.7152 * channel(color.y) + 0.0722 * channel(color.z)
    }

    let (light, dark) = (luminance(foreground), luminance(background));
    (light.max(dark) + 0.05) / (light.min(dark) + 0.05)
}

fn click(app: &mut App, cx: &mut Cx, path: &[LiveId]) {
    let button = app.ui.button(cx, path);
    let actions = cx.capture_actions(|inner_cx| {
        inner_cx.widget_action(
            button.widget_uid(),
            ButtonAction::Clicked(Default::default()),
        )
    });
    gated(app, |item_app| {
        item_app.handle_event(cx, &Event::Actions(actions))
    });
}

#[test]
fn graph_guidance_and_result_summary_have_operator_readable_contrast() -> TestResult {
    let (mut cx, app) = app()?;
    let background = vec4(7.0 / 255.0, 21.0 / 255.0, 34.0 / 255.0, 1.0);

    for path in [ids!(map_gesture_hint), ids!(graph_counts)] {
        let ratio = contrast_ratio(label_ink(&app, &mut cx, path), background);
        assert!(ratio >= 7.0, "{path:?} contrast is {ratio:.2}:1");
    }
    Ok(())
}

fn load_estate(app: &mut App, mut cx: &mut Cx, estate: Estate, error: Option<String>) {
    gated(app, |item_app| {
        item_app.apply_worker_event(
            &mut cx,
            crate::worker::WorkerEvent::Estate { estate, error },
        )
    });
}
#[test]
fn failed_estate_snapshot_keeps_excluded_count_visible_with_error() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            excluded: 7,
            ..Estate::default()
        },
        Some("edge read failed".to_owned()),
    );
    let status = app
        .table(&mut cx)
        .borrow::<ResourceTable>()
        .map(|table| table.status_line());
    assert_eq!(
        status.as_deref(),
        Some("edge read failed · 7 metadata records")
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "edge read failed · 7 metadata records"
    );
    Ok(())
}

fn rejected_path(app: &mut App, mut cx: &mut Cx) -> String {
    app.topology_path
        .launch(&mut app.topology_worker, ABSENT_DB, app.signal.clone());
    let mut waited = 0_u32;
    while !app.topology_path.poll() {
        assert!(waited < 4_000, "path search never completed");
        waited = waited.saturating_add(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.poll_workspace(&mut cx);
    app.topology_path.status().to_owned()
}

fn with_database(app: &mut App, _cx: &mut Cx) {
    app.worker_config = Some(WorkerConfig {
        database: Some(ABSENT_DB.to_owned()),
        ..WorkerConfig::default()
    });
}

#[test]
fn given_no_estate_when_the_estate_tab_opens_then_it_shows_loading() -> TestResult {
    let (mut cx, mut app) = app()?;
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(app.view_mode, ViewMode::Estate);
    assert_eq!(
        label(&app, &mut cx, ids!(inventory_workspace_title)),
        "Resource map"
    );
    assert!(app.ui.view(&mut cx, ids!(estate_pane)).visible());
    assert!(!app.ui.view(&mut cx, ids!(table_pane)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(search_input)).visible());
    assert_eq!(label(&app, &mut cx, ids!(estate_status)), "");
    Ok(())
}

#[test]
fn given_an_estate_when_it_loads_then_the_status_counts_it() -> TestResult {
    let (mut cx, mut app) = app()?;
    let estate = Estate {
        nodes: vec![row("a"), row("b")].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, None);
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "2 resources · 0 connections · 0 groups"
    );
    Ok(())
}

#[test]
fn given_unresolved_references_when_the_map_loads_then_the_status_counts_them() -> TestResult {
    for (unresolved, expected) in [
        (
            1,
            "1 resource · 0 connections · 0 groups · 1 reference to a resource not in the inventory",
        ),
        (
            1_200,
            "1 resource · 0 connections · 0 groups · 1,200 references to resources not in the inventory",
        ),
    ] {
        let (mut cx, mut app) = app()?;
        let estate = Estate {
            nodes: vec![row("a")].into(),
            unresolved_references: unresolved,
            ..Estate::default()
        };
        load_estate(&mut app, &mut cx, estate, None);
        click(&mut app, &mut cx, ids!(estate_tab));
        assert_eq!(label(&app, &mut cx, ids!(estate_status)), expected);
    }
    Ok(())
}

#[test]
fn deployed_status_counts_each_directed_relationship_sharing_one_line() -> TestResult {
    let (mut cx, mut app) = app()?;
    let a = row("a");
    let b = row("b");
    let edge = |from: &Row, to: &Row, label: &str| crate::data::Edge {
        from: from.key.clone(),
        to: to.key.clone(),
        label: label.to_owned(),
        provenance: "observed".to_owned(),
    };
    let estate = Estate {
        edges: vec![
            edge(&a, &b, "uses"),
            edge(&a, &b, "reads"),
            edge(&b, &a, "owns"),
        ],
        nodes: vec![a, b].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, None);
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "2 resources · 3 connections · 1 group"
    );
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let map = canvas
        .borrow::<crate::dag::estate::EstateMap>()
        .ok_or("missing estate map")?;
    assert_eq!(map.model().layout().edges().len(), 1);
    Ok(())
}

#[test]
fn estate_view_containment_button_switches_map_to_containment() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: vec![row("a"), row("b")].into(),
            ..Estate::default()
        },
        None,
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let map = canvas
        .borrow::<crate::dag::estate::EstateMap>()
        .ok_or("missing estate map")?;
    assert_eq!(
        map.current_view(),
        crate::dag::estate::views::EstateView::Estate
    );
    drop(map);
    click(&mut app, &mut cx, ids!(estate_view_containment));
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let map = canvas
        .borrow::<crate::dag::estate::EstateMap>()
        .ok_or("missing estate map")?;
    assert_eq!(
        map.current_view(),
        crate::dag::estate::views::EstateView::Containment
    );
    Ok(())
}

fn wait_for_estate_view(app: &mut App, cx: &mut Cx, view: crate::dag::estate::views::EstateView) {
    for _ in 0..200 {
        let done = app
            .ui
            .widget(cx, ids!(estate_canvas))
            .borrow::<crate::dag::estate::EstateMap>()
            .is_some_and(|map| map.current_view() == view && !map.view_waiting());
        if done {
            return;
        }
        gated(app, |item_app| {
            item_app.handle_event(cx, &Event::Signal);
        });
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("estate view did not finish: {view:?}");
}

#[test]
fn estate_view_containment_keeps_selected_resource_b_after_switching() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: vec![row("a"), row("b")].into(),
            ..Estate::default()
        },
        None,
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    select(&mut app, &mut cx, "b");
    click(&mut app, &mut cx, ids!(estate_view_containment));
    wait_for_estate_view(
        &mut app,
        &mut cx,
        crate::dag::estate::views::EstateView::Containment,
    );
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let map = canvas
        .borrow::<crate::dag::estate::EstateMap>()
        .ok_or("missing estate map")?;
    assert_eq!(
        map.current_view(),
        crate::dag::estate::views::EstateView::Containment
    );
    assert_eq!(map.selected_key(), Some("key-b"));
    Ok(())
}

#[test]
fn estate_view_sync_again_with_unchanged_data_submits_no_second_build() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: vec![row("a"), row("b")].into(),
            ..Estate::default()
        },
        None,
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    click(&mut app, &mut cx, ids!(estate_view_containment));
    wait_for_estate_view(
        &mut app,
        &mut cx,
        crate::dag::estate::views::EstateView::Containment,
    );
    let builds = app
        .ui
        .widget(&mut cx, ids!(estate_canvas))
        .borrow::<crate::dag::estate::EstateMap>()
        .map(|map| map.view_builds())
        .ok_or("missing estate map")?;
    assert_eq!(builds, 1);
    gated(&mut app, |item_app| {
        item_app.handle_event(&mut cx, &Event::Signal);
    });
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let map = canvas
        .borrow::<crate::dag::estate::EstateMap>()
        .ok_or("missing estate map")?;
    assert_eq!(map.view_builds(), 1);
    assert_eq!(
        map.current_view(),
        crate::dag::estate::views::EstateView::Containment
    );
    Ok(())
}

#[test]
fn estate_view_back_to_connections_ignores_late_event_flow_view() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: vec![row("a"), row("b")].into(),
            ..Estate::default()
        },
        None,
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    click(&mut app, &mut cx, ids!(estate_view_event_flow));
    wait_for_estate_view(
        &mut app,
        &mut cx,
        crate::dag::estate::views::EstateView::EventFlow,
    );
    click(&mut app, &mut cx, ids!(estate_view_connections));
    gated(&mut app, |item_app| {
        item_app.handle_event(&mut cx, &Event::Signal);
    });
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let map = canvas
        .borrow::<crate::dag::estate::EstateMap>()
        .ok_or("missing estate map")?;
    assert_eq!(
        map.current_view(),
        crate::dag::estate::views::EstateView::Estate
    );
    assert_eq!(map.view_builds(), 1);
    Ok(())
}

#[test]
fn estate_view_toolbar_has_exactly_one_active_view_each_time() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: vec![row("a"), row("b")].into(),
            ..Estate::default()
        },
        None,
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        app.estate_view,
        crate::dag::estate::views::EstateView::Estate
    );
    click(&mut app, &mut cx, ids!(estate_view_containment));
    assert_eq!(
        app.estate_view,
        crate::dag::estate::views::EstateView::Containment
    );
    click(&mut app, &mut cx, ids!(estate_view_event_flow));
    assert_eq!(
        app.estate_view,
        crate::dag::estate::views::EstateView::EventFlow
    );
    click(&mut app, &mut cx, ids!(estate_view_connections));
    assert_eq!(
        app.estate_view,
        crate::dag::estate::views::EstateView::Estate
    );
    Ok(())
}

#[test]
fn given_a_large_estate_when_the_map_opens_then_it_appears_once_its_layout_is_ready() -> TestResult
{
    let (mut cx, mut app) = app()?;
    let nodes = (0..2_001)
        .map(|index| row(&format!("node-{index}")))
        .collect::<Vec<_>>();
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: nodes.into(),
            ..Estate::default()
        },
        None,
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    let deadline = std::time::Instant::now()
        .checked_add(std::time::Duration::from_secs(30))
        .ok_or("deadline overflow")?;
    while label(&app, &mut cx, ids!(estate_status)) == "Laying out the map…"
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.handle_event(&mut cx, &Event::Signal);
    }
    assert!(label(&app, &mut cx, ids!(estate_status)).starts_with("2,001 resources"));
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let map = canvas
        .borrow::<crate::dag::estate::EstateMap>()
        .ok_or("missing estate map")?;
    assert_eq!(map.model().layout().node_count(), 2_001);
    assert!(map.message().is_empty());
    Ok(())
}

#[test]
fn given_a_failed_connections_read_with_no_resources_then_it_shows_the_failure() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate::default(),
        Some("connection refused".to_owned()),
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "Deployment unavailable"
    );
    Ok(())
}

#[test]
fn given_a_stale_result_after_clear_then_the_path_is_ignored() -> TestResult {
    let (mut cx, mut app) = app()?;
    with_database(&mut app, &mut cx);
    load(&mut app, &mut cx, vec![row("a"), row("b")]);
    select(&mut app, &mut cx, "a");
    app.topology_path.update(endpoint("a"), true);
    app.topology_path.update(endpoint("b"), false);
    app.topology_path
        .launch(&mut app.topology_worker, ABSENT_DB, app.signal.clone());
    assert!(!app.topology_path.can_search());
    app.topology_path.clear();
    let mut waited = 0_u32;
    while !app.topology_path.poll() {
        assert!(waited < 4_000, "stale path search never completed");
        waited = waited.saturating_add(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.poll_workspace(&mut cx);
    assert!(app.topology_path.graph().is_none());
    assert!(app.topology_path.evidence().is_empty());
    assert_eq!(
        app.topology_path.status(),
        "Use selected resources to set the start and target."
    );
    Ok(())
}

#[test]
fn given_a_rejected_path_result_then_the_status_shows_the_error() -> TestResult {
    let (mut cx, mut app) = app()?;
    with_database(&mut app, &mut cx);
    load(&mut app, &mut cx, vec![row("a"), row("b")]);
    click(&mut app, &mut cx, ids!(open_resource_graph));
    select(&mut app, &mut cx, "a");
    app.topology_path.update(endpoint("a"), true);
    app.topology_path.update(endpoint("b"), false);
    app.sync_view(&mut cx);
    assert_eq!(
        label(&app, &mut cx, ids!(path_from_label)),
        "Start · name-a · us-east-1"
    );
    assert_eq!(
        label(&app, &mut cx, ids!(path_to_label)),
        "Target · name-b · us-east-1"
    );
    assert!(app.ui.widget(&mut cx, ids!(path_controls)).visible());
    assert_eq!(
        label(&app, &mut cx, ids!(path_status)),
        "Ready to search outgoing relationships"
    );
    let status = rejected_path(&mut app, &mut cx);
    assert!(app.topology_path.graph().is_none());
    assert!(app.topology_path.evidence().is_empty());
    app.sync_view(&mut cx);
    assert_eq!(label(&app, &mut cx, ids!(path_status)), status);
    assert!(app.topology_path.can_search());
    Ok(())
}

#[test]
fn opening_relationships_for_another_resource_forgets_the_previous_trace() -> TestResult {
    let (mut cx, mut app) = app()?;
    with_database(&mut app, &mut cx);
    load(&mut app, &mut cx, vec![row("a"), row("b")]);
    select(&mut app, &mut cx, "a");
    app.topology_impact.launch(
        &mut app.topology_worker,
        ABSENT_DB,
        endpoint("a"),
        app.signal.clone(),
    );
    assert!(app.topology_impact.status().starts_with("a · "));
    select(&mut app, &mut cx, "b");
    click(&mut app, &mut cx, ids!(open_resource_graph));
    assert!(!app.topology_impact.active());
    assert!(!label(&app, &mut cx, ids!(impact_status)).starts_with("a · "));
    Ok(())
}

#[test]
fn given_a_rejected_impact_result_then_its_root_and_error_are_kept() -> TestResult {
    let (mut cx, mut app) = app()?;
    with_database(&mut app, &mut cx);
    load(&mut app, &mut cx, vec![row("a")]);
    click(&mut app, &mut cx, ids!(open_resource_graph));
    select(&mut app, &mut cx, "a");
    app.topology_impact.launch(
        &mut app.topology_worker,
        ABSENT_DB,
        endpoint("a"),
        app.signal.clone(),
    );
    assert!(!app.topology_impact.available());
    let mut waited = 0_u32;
    while !app.topology_impact.poll() {
        assert!(waited < 4_000, "impact search never completed");
        waited = waited.saturating_add(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.topology_impact.available());
    assert!(app.topology_impact.graph().is_none());
    app.sync_view(&mut cx);
    assert!(app.topology_impact.status().starts_with("a · "));
    assert!(app.topology_impact.active());
    assert!(label(&app, &mut cx, ids!(impact_status)).starts_with("a · "));
    Ok(())
}

#[test]
fn given_shutdown_while_a_search_is_pending_then_its_result_is_never_applied() -> TestResult {
    let (mut cx, mut app) = app()?;
    with_database(&mut app, &mut cx);
    load(&mut app, &mut cx, vec![row("a"), row("b")]);
    select(&mut app, &mut cx, "a");
    app.topology_path.update(endpoint("a"), true);
    app.topology_path.update(endpoint("b"), false);
    app.topology_path
        .launch(&mut app.topology_worker, ABSENT_DB, app.signal.clone());
    assert_eq!(
        app.topology_path.status(),
        "Searching directed relationships…"
    );
    app.handle_event(&mut cx, &Event::Shutdown);
    assert!(app.shutting_down);
    let deadline = std::time::Instant::now()
        .checked_add(std::time::Duration::from_secs(5))
        .ok_or("deadline overflow")?;
    while !matches!(app.topology_path.status(), s if s != "Searching directed relationships…")
        && std::time::Instant::now() < deadline
    {
        app.handle_event(&mut cx, &Event::Signal);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        app.topology_path.status(),
        "Searching directed relationships…"
    );
    assert!(app.topology_graph().is_none());
    Ok(())
}

#[test]
fn given_deployed_resources_and_unverified_records_when_estate_opens_then_status_keeps_both_denominators()
-> TestResult {
    let (mut cx, mut app) = app()?;
    let estate = Estate {
        nodes: vec![row("deployed")].into(),
        unclassified: 2,
        unreadable: 1,
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, Some("edges failed".to_owned()));
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "1 resource · 0 connections · 0 groups · connections incomplete · 2 unknown · 1 unreadable"
    );
    Ok(())
}

#[test]
fn estate_modes_keep_original_snapshot_counts_after_tag_projection() -> TestResult {
    use inventory_read::model::ResourceTag;

    for (excluded, unknown, unreadable, truncated, suffix, tag_notice) in [
        (
            3,
            2,
            1,
            true,
            " · 3 metadata records · 2 unknown · 1 unreadable",
            " · incomplete",
        ),
        (
            7,
            2,
            1,
            false,
            " · 7 metadata records · 2 unknown · 1 unreadable",
            "",
        ),
        (0, 0, 0, false, "", ""),
    ] {
        let (mut cx, mut app) = app()?;
        let mut resource = row("tagged");
        resource.tags = vec![ResourceTag {
            key: "Team".into(),
            value: "A".into(),
        }];
        resource.tags_truncated = truncated;
        load_estate(
            &mut app,
            &mut cx,
            Estate {
                nodes: vec![resource].into(),
                excluded,
                unclassified: unknown,
                unreadable,
                ..Estate::default()
            },
            None,
        );
        click(&mut app, &mut cx, ids!(estate_tab));
        let dependencies = format!("1 resource · 0 connections · 0 groups{suffix}");
        assert_eq!(label(&app, &mut cx, ids!(estate_status)), dependencies);

        click(&mut app, &mut cx, ids!(estate_tags));
        assert!(app.tag_mode);
        assert_eq!(
            label(&app, &mut cx, ids!(estate_status)),
            format!("1 resource · 1 tag · 1 membership{tag_notice}{suffix}")
        );

        click(&mut app, &mut cx, ids!(estate_tags));
        assert!(!app.tag_mode);
        assert_eq!(label(&app, &mut cx, ids!(estate_status)), dependencies);
    }
    Ok(())
}

#[test]
fn empty_ready_estate_status_reports_uncertainty_once() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            excluded: 3,
            unclassified: 2,
            unreadable: 1,
            ..Estate::default()
        },
        None,
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "No deployed resources verified in this snapshot · 0 connections · 0 groups · 3 metadata records · 2 unknown · 1 unreadable"
    );
    Ok(())
}

#[test]
fn given_no_deployed_resources_and_unverified_records_when_estate_fails_then_empty_is_not_reported()
-> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            unclassified: 2,
            unreadable: 1,
            ..Estate::default()
        },
        Some("edges failed".to_owned()),
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "edges failed · 2 unknown · 1 unreadable"
    );
    Ok(())
}
#[test]
fn given_an_excluded_only_estate_with_an_edge_read_error_when_opened_then_the_excluded_count_remains_visible()
-> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            excluded: 7,
            ..Estate::default()
        },
        Some("edges failed".to_owned()),
    );
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "edges failed · 7 metadata records"
    );
    Ok(())
}

#[test]
fn given_an_estate_read_error_with_resources_then_the_map_still_draws_and_says_so() -> TestResult {
    let (mut cx, mut app) = app()?;
    let mut estate = Estate {
        nodes: vec![row("a"), row("b")].into(),
        ..Estate::default()
    };
    estate.edges_truncated = true;
    load_estate(&mut app, &mut cx, estate, Some("edges failed".to_owned()));
    click(&mut app, &mut cx, ids!(estate_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(estate_status)),
        "2 resources · 0 connections · 0 groups · connections incomplete"
    );
    Ok(())
}

#[test]
fn given_a_cleared_path_when_the_graph_shows_a_path_then_the_neighborhood_is_requested()
-> TestResult {
    let (mut cx, mut app) = app()?;
    with_database(&mut app, &mut cx);
    load(&mut app, &mut cx, vec![row("a"), row("b")]);
    click(&mut app, &mut cx, ids!(open_resource_graph));
    select(&mut app, &mut cx, "a");
    gated(&mut app, |item_app| {
        item_app.topology_path.update(endpoint("a"), true);
        item_app.topology_path.update(endpoint("b"), false);
    });
    app.sync_view(&mut cx);
    click(&mut app, &mut cx, ids!(path_clear));
    assert!(app.topology_path.start.is_none());
    assert!(app.topology_path.target.is_none());
    assert!(!app.ui.widget(&mut cx, ids!(path_controls)).visible());
    assert_eq!(
        label(&app, &mut cx, ids!(path_from_label)),
        "Start · not set"
    );
    Ok(())
}

#[test]
fn given_the_estate_tab_when_a_dot_is_double_clicked_then_it_opens_in_the_graph() -> TestResult {
    let (mut cx, mut app) = app()?;
    let estate = Estate {
        nodes: vec![row("a"), row("b")].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, None);
    click(&mut app, &mut cx, ids!(estate_tab));
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let open = crate::dag::estate::EstateMapAction {
        key: Some("key-a".to_owned()),
        open: true,
    };
    let actions = cx.capture_actions(|inner_cx| inner_cx.widget_action(canvas.widget_uid(), open));
    gated(&mut app, |item_app| {
        item_app.handle_workspace_actions(&mut cx, &actions)
    });
    assert_eq!(app.view_mode, ViewMode::Graph);
    assert!(app.topology_overlay_hidden);
    assert!(!app.comparison_path_queued);
    assert!(app.topology_graph().is_none());
    assert_eq!(
        label(&app, &mut cx, ids!(inventory_workspace_title)),
        "Relationships"
    );
    Ok(())
}

#[test]
fn given_a_dot_single_click_on_the_estate_tab_then_it_only_selects() -> TestResult {
    let (mut cx, mut app) = app()?;
    let estate = Estate {
        nodes: vec![row("a")].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, None);
    click(&mut app, &mut cx, ids!(estate_tab));
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let pick = crate::dag::estate::EstateMapAction {
        key: Some("key-a".to_owned()),
        open: false,
    };
    let actions = cx.capture_actions(|inner_cx| inner_cx.widget_action(canvas.widget_uid(), pick));
    gated(&mut app, |item_app| {
        item_app.handle_workspace_actions(&mut cx, &actions)
    });
    assert_eq!(app.view_mode, ViewMode::Estate);
    let selected = app
        .table(&mut cx)
        .borrow::<ResourceTable>()
        .and_then(|table| table.selected_row().map(|row| row.id));
    assert_eq!(selected.as_deref(), Some("a"));
    Ok(())
}

#[test]
fn estate_chip_wrappers_follow_visible_services_on_every_page() -> TestResult {
    let (mut cx, mut app) = app()?;
    load_estate(&mut app, &mut cx, Estate::default(), None);
    click(&mut app, &mut cx, ids!(estate_tab));
    for (_, _, row_id) in super::ESTATE_CHIPS {
        assert!(!app.ui.widget(&mut cx, row_id).visible());
    }
    let nodes: Vec<_> = (0..9)
        .map(|index| {
            let mut entry = row(&format!("resource-{index}"));
            entry.kind = format!("AWS::Service{index:02}::Thing");
            entry
        })
        .collect();
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: nodes.into(),
            ..Estate::default()
        },
        None,
    );
    for (_, _, row_id) in super::ESTATE_CHIPS {
        assert!(app.ui.widget(&mut cx, row_id).visible());
    }
    click(&mut app, &mut cx, ids!(estate_service_next));
    for (index, (chip_id, _, row_id)) in super::ESTATE_CHIPS.iter().enumerate() {
        assert_eq!(app.ui.widget(&mut cx, row_id).visible(), index == 0);
        assert_eq!(app.ui.widget(&mut cx, chip_id).visible(), index == 0);
    }
    click(&mut app, &mut cx, ids!(estate_service_prev));
    for (_, _, row_id) in super::ESTATE_CHIPS {
        assert!(app.ui.widget(&mut cx, row_id).visible());
    }
    load_estate(&mut app, &mut cx, Estate::default(), None);
    for (_, _, row_id) in super::ESTATE_CHIPS {
        assert!(!app.ui.widget(&mut cx, row_id).visible());
    }
    Ok(())
}

#[test]
fn given_the_map_opens_on_the_largest_service_when_its_chip_is_clicked_then_the_scope_clears_and_stays_cleared()
-> TestResult {
    let (mut cx, mut app) = app()?;
    let estate = Estate {
        nodes: vec![row("a"), row("b")].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, None);
    click(&mut app, &mut cx, ids!(estate_tab));
    let scope = |app: &App, cx: &mut Cx| {
        app.ui
            .widget(cx, ids!(estate_canvas))
            .borrow::<crate::dag::estate::EstateMap>()
            .and_then(|map| map.scope().map(str::to_owned))
    };
    assert_eq!(scope(&app, &mut cx).as_deref(), Some("Example"));
    click(&mut app, &mut cx, ids!(estate_service_0));
    assert_eq!(scope(&app, &mut cx), None);
    let refreshed = Estate {
        nodes: vec![row("a"), row("b"), row("c")].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, refreshed, None);
    assert_eq!(scope(&app, &mut cx), None);
    click(&mut app, &mut cx, ids!(estate_service_0));
    assert_eq!(scope(&app, &mut cx).as_deref(), Some("Example"));
    Ok(())
}

#[test]
fn given_a_selected_dot_when_view_relationships_is_clicked_then_the_explorer_opens_on_that_resource()
-> TestResult {
    let (mut cx, mut app) = app()?;
    let estate = Estate {
        nodes: vec![row("a"), row("b")].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, None);
    click(&mut app, &mut cx, ids!(estate_tab));
    let canvas = app.ui.widget(&mut cx, ids!(estate_canvas));
    let pick = crate::dag::estate::EstateMapAction {
        key: Some("key-a".to_owned()),
        open: false,
    };
    let actions = cx.capture_actions(|inner_cx| inner_cx.widget_action(canvas.widget_uid(), pick));
    gated(&mut app, |item_app| {
        item_app.handle_workspace_actions(&mut cx, &actions)
    });
    click(&mut app, &mut cx, ids!(estate_open));
    assert_eq!(app.view_mode, ViewMode::Graph);
    assert_eq!(
        label(&app, &mut cx, ids!(inventory_workspace_title)),
        "Relationships"
    );
    let selected = app
        .table(&mut cx)
        .borrow::<ResourceTable>()
        .and_then(|table| table.selected_row().map(|row| row.id));
    assert_eq!(selected.as_deref(), Some("a"));
    Ok(())
}

#[test]
fn given_map_focus_when_it_is_toggled_then_the_rails_hide_and_the_button_offers_exit() -> TestResult
{
    let (mut cx, mut app) = app()?;
    click(&mut app, &mut cx, ids!(open_resource_graph));
    assert_eq!(app.view_mode, ViewMode::Graph);
    assert!(!app.map_focus);
    click(&mut app, &mut cx, ids!(map_focus));
    assert!(app.map_focus);
    assert!(!app.ui.widget(&mut cx, ids!(facet_rail)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(inspector_rail)).visible());
    click(&mut app, &mut cx, ids!(map_focus));
    assert!(!app.map_focus);
    assert!(app.ui.widget(&mut cx, ids!(facet_rail)).visible());
    click(&mut app, &mut cx, ids!(map_focus));
    assert!(app.map_focus);
    click(&mut app, &mut cx, ids!(estate_tab));
    assert!(!app.map_focus);
    Ok(())
}

#[test]
fn given_another_tab_when_the_resource_search_is_focused_then_the_inventory_opens() -> TestResult {
    let (mut cx, mut app) = app()?;
    click(&mut app, &mut cx, ids!(saved_views));
    assert_eq!(app.view_mode, ViewMode::Saved);
    assert!(app.ui.widget(&mut cx, ids!(saved_workspace)).visible());
    gated(&mut app, |item_app| item_app.focus_resource_search(&mut cx));
    assert_eq!(app.view_mode, ViewMode::Table);
    assert!(app.focus_search_after_draw);
    assert!(!app.ui.widget(&mut cx, ids!(saved_workspace)).visible());
    assert!(app.ui.widget(&mut cx, ids!(inventory_workspace)).visible());
    gated(&mut app, |item_app| item_app.focus_resource_search(&mut cx));
    assert_eq!(app.view_mode, ViewMode::Table);
    Ok(())
}

#[test]
fn given_no_loaded_rows_when_they_are_exported_then_the_panel_says_so() -> TestResult {
    let (mut cx, mut app) = app()?;
    click(&mut app, &mut cx, ids!(saved_views));
    click(&mut app, &mut cx, ids!(export_loaded));
    let status = app
        .ui
        .widget(&mut cx, ids!(saved_panel))
        .label(&mut cx, ids!(status))
        .text();
    assert_eq!(status, "There are no loaded resources to copy");
    Ok(())
}

#[test]
fn given_each_view_mode_when_tabs_are_styled_then_exactly_one_top_control_is_active() {
    const CONTROLS: [TopControl; 7] = [
        TopControl::Inventory,
        TopControl::Estate,
        TopControl::Overview,
        TopControl::Tags,
        TopControl::Cost,
        TopControl::Ontology,
        TopControl::CollectionStatus,
    ];
    let expected = [
        (ViewMode::Table, TopControl::Inventory),
        (ViewMode::Graph, TopControl::Inventory),
        (ViewMode::Investigation, TopControl::Inventory),
        (ViewMode::Saved, TopControl::Inventory),
        (ViewMode::Estate, TopControl::Estate),
        (ViewMode::Overview, TopControl::Overview),
        (ViewMode::Tags, TopControl::Tags),
        (ViewMode::Cost, TopControl::Cost),
        (ViewMode::Ontology, TopControl::Ontology),
        (ViewMode::Fleet, TopControl::CollectionStatus),
    ];
    for (mode, control) in expected {
        assert_eq!(active_top_control(mode), control, "{mode:?}");
        let active = CONTROLS
            .into_iter()
            .filter(|candidate| is_active(*candidate, mode))
            .count();
        assert_eq!(active, 1, "{mode:?} activates one control");
    }
}

#[test]
fn given_a_rail_wider_than_forty_percent_of_the_window_then_it_is_held_at_forty_percent() {
    assert_eq!(
        super::clamp_pane_width(1_000.0, 1_440.0, RAIL_MIN_WIDTH),
        576.0
    );
    assert_eq!(
        super::clamp_pane_width(400.0, 1_440.0, RAIL_MIN_WIDTH),
        400.0
    );
}

#[test]
fn given_a_pane_narrower_than_its_minimum_then_it_is_held_at_the_minimum() {
    assert_eq!(
        super::clamp_pane_width(40.0, 1_440.0, RAIL_MIN_WIDTH),
        RAIL_MIN_WIDTH
    );
    assert_eq!(
        super::clamp_pane_width(0.0, 1_440.0, INSPECTOR_MIN_WIDTH),
        220.0
    );
}

#[test]
fn given_a_window_too_narrow_for_the_minimum_then_the_minimum_wins_over_forty_percent() {
    assert_eq!(
        super::clamp_pane_width(300.0, 400.0, INSPECTOR_MIN_WIDTH),
        220.0
    );
    assert_eq!(
        super::clamp_pane_width(120.0, 400.0, INSPECTOR_MIN_WIDTH),
        220.0
    );
}

#[test]
fn given_one_loaded_resource_copied_as_tsv_then_the_status_is_singular() {
    assert_eq!(
        super::tsv_copy_status(1, 1),
        "Copied 1 loaded resource as TSV"
    );
    assert_eq!(
        super::tsv_copy_status(3, 3),
        "Copied 3 loaded resources as TSV"
    );
    assert_eq!(
        super::tsv_copy_status(5_000, 6_000),
        "Copied the first 5000 of 6000 loaded resources as TSV"
    );
}

#[test]
fn relationships_cannot_open_the_previous_result_while_search_is_loading() -> TestResult {
    let (mut cx, mut app) = app()?;
    with_database(&mut app, &mut cx);
    load(&mut app, &mut cx, vec![row("previous")]);
    app.set_view_mode(&mut cx, ViewMode::Table);
    let table = app.table(&mut cx);
    table
        .borrow_mut::<ResourceTable>()
        .ok_or("missing table")?
        .set_loading(true);
    app.refresh(&mut cx);
    app.open_relationships(&mut cx);
    assert!(app.view_mode == ViewMode::Table);
    table
        .borrow_mut::<ResourceTable>()
        .ok_or("missing table")?
        .set_loading(false);
    app.refresh(&mut cx);
    app.open_relationships(&mut cx);
    assert!(app.view_mode == ViewMode::Graph);
    Ok(())
}

fn queued(app: &mut App, action: impl FnOnce(&mut App) -> TestResult) -> TestResult {
    let QueuedWorker { worker, start } = support::queued(WorkerConfig::default(), 16, 64);
    app.worker = Some(worker);
    let result = action(app);
    drop(start);
    drop(app.worker.take());
    result
}

fn explored(root: &str, neighbour: &str) -> crate::worker::ExploreOutcome {
    crate::worker::ExploreOutcome::Loaded {
        graph: crate::data::Graph {
            tag_root: Some(format!("key-{root}")),
            nodes: vec![row(root), row(neighbour)],
            edges: vec![crate::data::Edge {
                from: format!("key-{root}"),
                to: format!("key-{neighbour}"),
                label: "uses".to_owned(),
                provenance: "model".to_owned(),
            }],
            ..crate::data::Graph::default()
        },
        error: None,
    }
}

fn explore(app: &mut App, cx: &mut Cx, root: &str, neighbour: &str) {
    app.explore_pending
        .request(crate::explore::pending::Purpose::Seed, row(root), 1);
    app.explore_ticket = 1;
    app.apply_explore_outcome(cx, 1, explored(root, neighbour));
}

#[test]
fn given_an_explored_resource_when_another_dot_is_double_clicked_then_the_explorer_moves_to_it()
-> TestResult {
    let (mut cx, mut app) = app()?;
    let estate = Estate {
        nodes: vec![row("a"), row("old")].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, None);
    explore(&mut app, &mut cx, "old", "old-neighbour");
    click(&mut app, &mut cx, ids!(estate_tab));
    let canvas = app.ui.widget(&cx, ids!(estate_canvas));
    let open = crate::dag::estate::EstateMapAction {
        key: Some("key-a".to_owned()),
        open: true,
    };
    let actions = cx.capture_actions(|inner_cx| inner_cx.widget_action(canvas.widget_uid(), open));
    queued(&mut app, |item_app| {
        item_app.handle_workspace_actions(&mut cx, &actions);
        assert_eq!(item_app.view_mode, ViewMode::Graph);
        assert_eq!(
            item_app.selected_row(&mut cx).map(|row| row.id),
            Some("a".to_owned())
        );
        assert_eq!(item_app.explore.root(), None);
        assert_eq!(item_app.explore_ticket, 2);
        Ok(())
    })
}

#[test]
fn given_an_explored_resource_when_the_inventory_refreshes_then_its_relationships_load_again()
-> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("a"), row("before")]);
    explore(&mut app, &mut cx, "a", "before");
    app.set_view_mode(&mut cx, ViewMode::Graph);
    let snapshot = || crate::worker::WorkerEvent::Snapshot {
        counts: Counts::default(),
        rows: vec![row("a"), row("after")],
        total: 2,
        has_more: false,
        error: None,
    };
    queued(&mut app, |item_app| {
        item_app.apply_worker_event(&mut cx, snapshot());
        assert!(item_app.explore.contains("key-before"));
        assert_eq!(item_app.explore_pending.waiting_seed(), None);

        item_app.refresh_estate(&mut cx);
        Ok(())
    })?;
    queued(&mut app, |item_app| {
        item_app.apply_worker_event(&mut cx, snapshot());
        assert_eq!(
            item_app.explore_pending.waiting_seed().map(|row| row.key),
            Some("key-a".to_owned())
        );
        let ticket = item_app.explore_ticket;
        item_app.apply_explore_outcome(&mut cx, ticket, explored("a", "after"));
        assert!(item_app.explore.contains("key-after"));
        assert!(!item_app.explore.contains("key-before"));
        Ok(())
    })
}

fn operations_status(app: &App, cx: &mut Cx) -> String {
    app.ui
        .widget(cx, ids!(ops_panel))
        .label(cx, ids!(ops_status))
        .text()
}

#[test]
fn collection_status_loads_on_demand_and_refreshes_with_inventory() -> TestResult {
    const LOADING: &str = "Loading API checks…";
    const REJECTED_DB: &str = "postgres://nobody@127.0.0.1:1/absent?sslmode=invalid";
    let (mut cx, mut app) = app()?;
    app.ui
        .widget(&cx, ids!(ops_panel))
        .borrow_mut::<crate::operations::OperationsPanel>()
        .ok_or("missing operations panel")?
        .set_database(&mut cx, Some(REJECTED_DB));
    let initial = operations_status(&app, &mut cx);
    app.set_view_mode(&mut cx, ViewMode::Overview);
    assert_eq!(operations_status(&app, &mut cx), initial);
    app.set_view_mode(&mut cx, ViewMode::Fleet);
    assert_eq!(operations_status(&app, &mut cx), LOADING);
    let mut waited = 0_u32;
    while operations_status(&app, &mut cx) == LOADING {
        assert!(waited < 4_000, "operations report never completed");
        waited = waited.saturating_add(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.poll_workspace(&mut cx);
    }
    queued(&mut app, |item_app| {
        item_app.refresh_estate(&mut cx);
        assert_eq!(operations_status(item_app, &mut cx), LOADING);
        Ok(())
    })
}

#[test]
fn returning_from_an_out_of_scope_neighbour_restores_the_inspected_inventory_row() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("first"), row("policy")]);
    select(&mut app, &mut cx, "policy");
    queued(&mut app, |item_app| {
        item_app.set_view_mode(&mut cx, ViewMode::Graph);
        assert!(item_app.request_selection(&mut cx, row("role")));
        assert_eq!(label(item_app, &mut cx, ids!(detail_id)), "role");
        item_app.set_view_mode(&mut cx, ViewMode::Overview);
        item_app.set_view_mode(&mut cx, ViewMode::Table);
        assert_eq!(label(item_app, &mut cx, ids!(detail_id)), "policy");
        assert_eq!(item_app.selected_row(&mut cx), Some(row("policy")));
        Ok(())
    })?;
    queued(&mut app, |item_app| {
        item_app.set_view_mode(&mut cx, ViewMode::Graph);
        assert!(item_app.request_selection(&mut cx, row("first")));
        item_app.set_view_mode(&mut cx, ViewMode::Table);
        assert_eq!(label(item_app, &mut cx, ids!(detail_id)), "first");
        assert_eq!(item_app.selected_row(&mut cx), Some(row("first")));
        Ok(())
    })
}

#[test]
fn returning_to_empty_inventory_clears_neighbour_details() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, Vec::new());
    queued(&mut app, |item_app| {
        item_app.set_view_mode(&mut cx, ViewMode::Graph);
        assert!(item_app.request_selection(&mut cx, row("role")));
        item_app.set_view_mode(&mut cx, ViewMode::Table);
        assert!(item_app.selected_row(&mut cx).is_none());
        assert!(!item_app.ui.view(&mut cx, ids!(detail_body)).visible());
        Ok(())
    })
}

#[test]
fn opening_a_collection_region_preserves_deployment_scope_and_clears_stale_filters() -> TestResult {
    let (mut cx, mut app) = app()?;
    let class = crate::data::RecordClass::WithoutBenchmarks;
    queued(&mut app, |item_app| {
        assert!(item_app.request_filter(
            &mut cx,
            Filter {
                class,
                query: "policy".to_owned(),
                ..Filter::default()
            }
        ));
        item_app.set_changed_within(&mut cx, ChangedWithin::Day);
        Ok(())
    })?;
    queued(&mut app, |item_app| {
        item_app.open_collection_region(&mut cx, "a".to_owned(), "r".to_owned());
        assert_eq!(
            item_app.filter(&mut cx),
            Filter {
                account: Some("a".to_owned()),
                region: Some("r".to_owned()),
                class,
                ..Filter::default()
            }
        );
        assert_eq!(
            item_app
                .table(&mut cx)
                .borrow::<ResourceTable>()
                .map(|t| t.changed_within()),
            Some(ChangedWithin::Day)
        );
        Ok(())
    })
}

pub(in crate::app) fn draw_table(app: &App, cx: &mut Cx) -> (DrawPass, DrawList2d) {
    draw_controls(app.table(cx), cx, dvec2(1_000.0, 600.0))
}

fn draw_controls(table: WidgetRef, cx: &mut Cx, size: Vec2d) -> (DrawPass, DrawList2d) {
    let pass = DrawPass::new(cx);
    let mut list = DrawList2d::new(cx);
    pass.set_size(cx, size);
    let event = DrawEvent::default();
    let mut draw = CxDraw::new(cx, &event);
    let mut next_cx = Cx2d::new(&mut draw);
    next_cx.begin_pass(&pass, None);
    list.begin_always(&mut next_cx);
    next_cx.begin_root_turtle(size, Layout::flow_down());
    table.draw_all(&mut next_cx, &mut Scope::empty());
    next_cx.end_pass_sized_turtle();
    list.end(&mut next_cx);
    next_cx.end_pass(&pass);
    (pass, list)
}

pub(in crate::app) fn pointer_press(abs: Vec2d, button: MouseButton, time: f64) -> MouseDownEvent {
    MouseDownEvent {
        abs,
        button,
        window_id: WindowId(1, 1),
        modifiers: KeyModifiers::default(),
        handled: std::cell::Cell::new(Area::Empty),
        time,
    }
}

fn pointer_release(down: &MouseDownEvent, abs: Vec2d) -> Event {
    Event::MouseUp(MouseUpEvent {
        abs,
        button: down.button,
        window_id: down.window_id,
        modifiers: down.modifiers,
        time: down.time + 0.04,
    })
}

pub(in crate::app) fn pointer_click(app: &mut App, cx: &mut Cx, press: MouseDownEvent) {
    let up = pointer_release(&press, press.abs);
    app.drill_event(cx, &Event::MouseDown(press));
    app.drill_event(cx, &up);
}

fn double_click(app: &mut App, cx: &mut Cx, abs: Vec2d) {
    for time in [1.0, 1.2] {
        pointer_click(app, cx, pointer_press(abs, MouseButton::PRIMARY, time));
    }
}

pub(in crate::app) fn pick_resource_action(app: &mut App, cx: &mut Cx, id: LiveId) {
    let owner = live_id!(resource_actions);
    let actions = cx.capture_actions(|inner_cx| {
        inner_cx.action(MenuAction::Picked { owner, id });
        inner_cx.action(MenuAction::Closed { owner });
    });
    app.ui.menu_layer(cx, ids!(menus)).close(cx);
    assert!(app.handle_resource_menu(cx, &actions));
}

#[test]
fn secondary_click_waits_for_a_matching_release_and_filters_to_the_clicked_row() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("policy"), row("other")]);
    select(&mut app, &mut cx, "other");
    let _drawn = draw_table(&app, &mut cx);
    let point = dvec2(300.0, 18.0);
    let press = pointer_press(point, MouseButton::SECONDARY, 1.0);
    let up = pointer_release(&press, point);
    assert!(app.drill_event(&mut cx, &Event::MouseDown(press)));
    assert!(app.resource_menu.is_none());
    assert!(app.drill_event(&mut cx, &up));
    assert!(app.ui.menu_layer(&mut cx, ids!(menus)).is_open());
    assert_eq!(app.selected_row(&mut cx), Some(row("other")));
    queued(&mut app, |item_app| {
        pick_resource_action(item_app, &mut cx, live_id!(inspect_resource));
        let filter = item_app.filter(&mut cx);
        assert_eq!(filter.query, "id=policy");
        assert_eq!(filter.account, Some(row("policy").account));
        assert_eq!(filter.region, Some(row("policy").region));
        assert_eq!(filter.kind, Some(row("policy").kind));
        assert!(item_app.resource_menu.is_none());
        Ok(())
    })
}

#[test]
fn another_right_click_outside_the_menu_retargets_without_selecting_the_row() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(
        &mut app,
        &mut cx,
        vec![row("first"), row("second"), row("third")],
    );
    select(&mut app, &mut cx, "first");
    let _drawn = draw_table(&app, &mut cx);
    // Unlike a drill-only click, the second press must reach the actual
    // window's menu layer for its click-away handling.
    let window = app
        .ui
        .window(&mut cx, ids!(main_window))
        .window_id()
        .ok_or("missing main window")?;
    for (time, point, target) in [
        (1.0, dvec2(550.0, 55.0), "second"),
        (1.3, dvec2(80.0, 92.0), "third"),
    ] {
        assert_eq!(
            app.table(&mut cx)
                .borrow::<ResourceTable>()
                .ok_or("missing table")?
                .resource_at(&cx, point),
            Some(row(target).key)
        );
        let mut down = pointer_press(point, MouseButton::SECONDARY, time);
        down.window_id = window;
        let up = pointer_release(&down, point);
        let actions =
            cx.capture_actions(|inner_cx| app.handle_event(inner_cx, &Event::MouseDown(down)));
        assert!(!app.ui.menu_layer(&mut cx, ids!(menus)).is_open());
        app.handle_event(&mut cx, &Event::Actions(actions));
        app.handle_event(&mut cx, &up);
        assert!(app.ui.menu_layer(&mut cx, ids!(menus)).is_open());
        assert_eq!(app.selected_row(&mut cx), Some(row("first")));
    }
    queued(&mut app, |item_app| {
        pick_resource_action(item_app, &mut cx, live_id!(inspect_resource));
        assert_eq!(item_app.filter(&mut cx).query, "id=third");
        Ok(())
    })
}

#[test]
fn a_drag_or_distant_second_click_does_not_open_resource_actions_or_a_graph() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("policy")]);
    let _drawn = draw_table(&app, &mut cx);
    let point = dvec2(300.0, 18.0);
    let far = dvec2(400.0, 18.0);
    let press = pointer_press(point, MouseButton::SECONDARY, 1.0);
    let up = pointer_release(&press, point);
    app.drill_event(&mut cx, &Event::MouseDown(press));
    app.drill_event(
        &mut cx,
        &Event::MouseMove(MouseMoveEvent {
            abs: far,
            lock_delta: Vec2d::default(),
            window_id: WindowId(1, 1),
            modifiers: KeyModifiers::default(),
            time: 1.02,
            handled: std::cell::Cell::new(Area::Empty),
        }),
    );
    assert!(!app.drill_event(&mut cx, &up));
    assert!(app.resource_menu.is_none());
    pointer_click(
        &mut app,
        &mut cx,
        pointer_press(point, MouseButton::PRIMARY, 2.0),
    );
    pointer_click(
        &mut app,
        &mut cx,
        pointer_press(far, MouseButton::PRIMARY, 2.2),
    );
    assert_eq!(app.view_mode, ViewMode::Table);
    Ok(())
}

#[test]
fn control_click_rejects_a_resource_removed_before_picking_an_action() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("old")]);
    let _drawn = draw_table(&app, &mut cx);
    let mut press = pointer_press(dvec2(300.0, 18.0), MouseButton::PRIMARY, 1.0);
    press.modifiers.control = true;
    pointer_click(&mut app, &mut cx, press);
    assert!(app.resource_menu.is_some());
    load(&mut app, &mut cx, vec![row("new")]);
    pick_resource_action(&mut app, &mut cx, live_id!(explore_resource));
    assert_eq!(app.view_mode, ViewMode::Table);
    assert_eq!(app.selected_row(&mut cx), Some(row("new")));
    Ok(())
}

#[test]
fn given_an_open_command_palette_when_it_is_clicked_then_the_table_row_behind_it_stays_closed()
-> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("a")]);
    let estate = Estate {
        nodes: vec![row("a")].into(),
        ..Estate::default()
    };
    load_estate(&mut app, &mut cx, estate, None);
    let _drawn = draw_table(&app, &mut cx);
    let abs = dvec2(300.0, 18.0);
    let behind = app
        .table(&mut cx)
        .borrow::<ResourceTable>()
        .and_then(|table| table.resource_at(&cx, abs));
    assert_eq!(behind.as_deref(), Some("key-a"));
    queued(&mut app, |item_app| {
        item_app.toggle_command_palette(&mut cx);
        double_click(item_app, &mut cx, abs);
        assert_eq!(item_app.view_mode, ViewMode::Table);

        item_app.close_command_palette(&mut cx);
        double_click(item_app, &mut cx, abs);
        assert_eq!(item_app.view_mode, ViewMode::Graph);
        Ok(())
    })
}

#[test]
fn overview_distinguishes_loading_from_a_completed_empty_filter() -> TestResult {
    let (mut cx, mut app) = app()?;
    {
        let table = app.table(&mut cx);
        table
            .borrow_mut::<ResourceTable>()
            .ok_or("missing table")?
            .set_loading(true);
    }
    click(&mut app, &mut cx, ids!(overview_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(overview_scope)),
        "Loading inventory…"
    );
    assert!(!app.ui.widget(&mut cx, ids!(overview_empty)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(overview_breakdown)).visible());

    let table = app.table(&mut cx);
    let filter = crate::data::Filter {
        query: "no-such-resource".to_owned(),
        ..crate::data::Filter::default()
    };
    {
        let mut resolved_table = table.borrow_mut::<ResourceTable>().ok_or("missing table")?;
        assert!(resolved_table.apply_filter_result(&mut cx, filter, Ok(())));
    }
    gated(&mut app, |item_app| {
        item_app.apply_worker_event(
            &mut cx,
            WorkerEvent::Snapshot {
                counts: Counts::default(),
                rows: Vec::new(),
                total: 0,
                has_more: false,
                error: None,
            },
        )
    });
    assert!(label(&app, &mut cx, ids!(overview_scope)).contains("no-such-resource"));
    assert_eq!(
        label(&app, &mut cx, ids!(overview_empty)),
        "No matching resources"
    );
    assert!(app.ui.widget(&mut cx, ids!(overview_empty)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(overview_breakdown)).visible());
    Ok(())
}

#[test]
fn overview_counts_deployments_not_versions_or_filtered_graph_nodes() -> TestResult {
    use crate::data::{Filter, RecordClass};
    use inventory_assessment::evidence::estate::{
        EstateDisposition::*, EstateReason, EstateRecord,
    };

    let (mut cx, mut app) = app()?;
    let table = app.table(&mut cx);
    let filter = Filter {
        class: RecordClass::All,
        ..Filter::default()
    };
    table
        .borrow_mut::<ResourceTable>()
        .ok_or("missing table")?
        .apply_filter_result(&mut cx, filter, Ok(()));
    let rows = vec![
        row("prod"),
        row("arn:aws:function:awsi-bench-one"),
        row("version"),
    ];
    load(&mut app, &mut cx, rows.clone());
    click(&mut app, &mut cx, ids!(overview_tab));
    assert_eq!(app.filter(&mut cx).class, RecordClass::Deployed);
    assert_eq!(label(&app, &mut cx, ids!(overview_deployed_count)), "—");
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "—");
    load(&mut app, &mut cx, rows[..2].to_vec());
    app.sync_inventory_panels(&mut cx);
    let records = [
        ("prod", Deployed),
        ("arn:aws:function:awsi-bench-one", Deployed),
        ("awsi-bench-one/$LATEST", Excluded),
        ("unsupported", Unknown),
        ("bad", Unreadable),
    ]
    .into_iter()
    .map(|(id, disposition)| EstateRecord {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::Example::Thing".to_owned(),
        id: id.to_owned(),
        disposition,
        reason: EstateReason::OwnerCreated,
        exclusion: None,
        evidence: Default::default(),
    })
    .collect::<Vec<_>>();
    let unreadable = records.last().ok_or("missing unreadable example")?.clone();
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            nodes: rows.into(),
            unclassified: 1,
            unreadable: 1,
            records: records.into(),
            ..Estate::default()
        },
        None,
    );
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "2");
    assert_eq!(label(&app, &mut cx, ids!(overview_deployed_count)), "2");
    assert_eq!(label(&app, &mut cx, ids!(overview_metadata_count)), "1");
    assert!(!app.ui.widget(&mut cx, ids!(overview_names)).visible());
    click(&mut app, &mut cx, ids!(overview_name_toggle));
    assert!(app.ui.widget(&mut cx, ids!(overview_names)).visible());
    assert_eq!(label(&app, &mut cx, ids!(overview_without_benchmarks)), "1");
    assert_eq!(label(&app, &mut cx, ids!(overview_benchmark_count)), "1");
    click(&mut app, &mut cx, ids!(overview_name_toggle));
    assert!(!app.ui.widget(&mut cx, ids!(overview_names)).visible());
    let note = label(&app, &mut cx, ids!(overview_data_note));
    assert!(
        note.contains("Versions, settings and defaults")
            && note.contains("already in your account")
            && note.contains("aren’t separate deployed resources")
    );
    assert!(app.ui.widget(&mut cx, ids!(overview_unknown)).visible());
    let pending = label(&app, &mut cx, ids!(overview_unverified));
    assert!(pending.contains("Unclassified: 1") && pending.contains("Resources or Metadata"));
    assert_eq!(
        label(&app, &mut cx, ids!(overview_unreadable)),
        "1 record couldn’t be read."
    );

    load(&mut app, &mut cx, Vec::new());
    app.sync_inventory_panels(&mut cx);
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "0");
    assert_eq!(label(&app, &mut cx, ids!(overview_deployed_count)), "2");
    assert_eq!(
        label(&app, &mut cx, ids!(overview_empty)),
        "No matching resources"
    );
    load_estate(
        &mut app,
        &mut cx,
        Estate {
            records: vec![unreadable].into(),
            unreadable: 1,
            ..Estate::default()
        },
        None,
    );
    assert!(!app.ui.widget(&mut cx, ids!(overview_unknown)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(overview_unverified)).visible());
    assert!(app.ui.widget(&mut cx, ids!(overview_unreadable)).visible());
    load_estate(&mut app, &mut cx, Estate::default(), None);
    assert_eq!(label(&app, &mut cx, ids!(overview_deployed_count)), "0");
    assert!(!app.ui.widget(&mut cx, ids!(overview_unknown)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(overview_unverified)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(overview_unreadable)).visible());
    load_estate(
        &mut app,
        &mut cx,
        Estate::default(),
        Some("missing catalog".to_owned()),
    );
    assert_eq!(label(&app, &mut cx, ids!(overview_deployed_count)), "—");
    Ok(())
}

#[test]
fn overview_badge_and_checked_control_follow_the_name_filter() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("example")]);
    click(&mut app, &mut cx, ids!(overview_tab));
    click(&mut app, &mut cx, ids!(overview_name_toggle));
    click(&mut app, &mut cx, ids!(overview_normal));
    assert_eq!(
        label(&app, &mut cx, ids!(overview_class)),
        "HIDE AWSI-BENCH-"
    );
    assert_eq!(
        app.ui.button(&mut cx, ids!(overview_normal)).text(),
        "✓ Hide awsi-bench-"
    );
    assert_eq!(
        app.ui.button(&mut cx, ids!(overview_deployed)).text(),
        "Resources"
    );
    click(&mut app, &mut cx, ids!(overview_normal));
    assert_eq!(label(&app, &mut cx, ids!(overview_class)), "RESOURCES");
    assert_eq!(
        app.ui.button(&mut cx, ids!(overview_deployed)).text(),
        "✓ Resources"
    );
    click(&mut app, &mut cx, ids!(overview_excluded));
    assert_eq!(label(&app, &mut cx, ids!(overview_class)), "METADATA");
    Ok(())
}

#[test]
fn overview_leaves_an_empty_unclassified_category_without_losing_the_search() -> TestResult {
    use crate::data::RecordClass;
    for already_loaded in [true, false] {
        let (mut cx, mut app) = app()?;
        let filter = Filter {
            class: RecordClass::Unknown,
            query: "worker".into(),
            ..Filter::default()
        };
        app.table(&mut cx)
            .borrow_mut::<ResourceTable>()
            .ok_or("missing table")?
            .apply_filter_result(&mut cx, filter, Ok(()));
        load(&mut app, &mut cx, Vec::new());
        if already_loaded {
            load_estate(&mut app, &mut cx, Estate::default(), None);
        }
        click(&mut app, &mut cx, ids!(overview_tab));
        if !already_loaded {
            load_estate(&mut app, &mut cx, Estate::default(), None);
        }
        assert_eq!(app.filter(&mut cx).class, RecordClass::Deployed);
        assert_eq!(app.filter(&mut cx).query, "worker");
        assert!(!app.ui.widget(&mut cx, ids!(overview_unknown)).visible());
        assert_eq!(label(&app, &mut cx, ids!(overview_class)), "RESOURCES");
        click(&mut app, &mut cx, ids!(workspace_back));
        assert_eq!(app.filter(&mut cx).class, RecordClass::Unknown);
    }
    Ok(())
}

#[test]
fn overview_keeps_inventory_errors_distinct_from_empty_results() -> TestResult {
    let (mut cx, mut app) = app()?;
    {
        let table = app.table(&mut cx);
        table
            .borrow_mut::<ResourceTable>()
            .ok_or("missing table")?
            .apply_snapshot(
                &mut cx,
                Counts::default(),
                Vec::new(),
                0,
                false,
                Some("inventory query failed".to_owned()),
            );
    }
    click(&mut app, &mut cx, ids!(overview_tab));
    assert_eq!(
        label(&app, &mut cx, ids!(overview_scope)),
        "Inventory unavailable · inventory query failed"
    );
    assert!(!app.ui.widget(&mut cx, ids!(overview_empty)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(overview_breakdown)).visible());
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "—");
    Ok(())
}

#[test]
fn overview_refreshes_filtered_totals_when_deployment_classification_changes() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, Vec::new());
    click(&mut app, &mut cx, ids!(overview_tab));
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "0");
    assert!(app.ui.widget(&mut cx, ids!(overview_empty)).visible());

    let reason = "deployment classification unavailable";
    load_estate(
        &mut app,
        &mut cx,
        Estate::default(),
        Some(reason.to_owned()),
    );
    assert_eq!(
        label(&app, &mut cx, ids!(overview_scope)),
        format!("Inventory unavailable · {reason}")
    );
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "—");
    assert!(!app.ui.widget(&mut cx, ids!(overview_empty)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(overview_history)).visible());

    load_estate(&mut app, &mut cx, Estate::default(), None);
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "0");
    assert!(app.ui.widget(&mut cx, ids!(overview_empty)).visible());
    Ok(())
}

#[test]
fn overview_shows_a_synchronous_next_page_error_without_losing_loaded_rows() -> TestResult {
    let (mut cx, mut app) = app()?;
    assert!(app.worker.is_none());
    app.view_mode = ViewMode::Overview;
    {
        let table = app.table(&mut cx);
        table
            .borrow_mut::<ResourceTable>()
            .ok_or("missing table")?
            .apply_snapshot(&mut cx, Counts::default(), vec![row("a")], 2, true, None);
    }
    app.sync_inventory_panels(&mut cx);
    assert_eq!(
        label(&app, &mut cx, ids!(overview_scope)),
        "Loading inventory…  1 resource read"
    );
    app.request_more(&mut cx);
    let scope = label(&app, &mut cx, ids!(overview_scope));
    assert!(scope.starts_with("Inventory unavailable · "));
    assert!(scope.contains("1 of 2 loaded"));
    assert!(scope.contains("inventory worker is not running"));
    assert!(scope.contains("Refresh to retry"));
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "—");
    assert!(!app.ui.widget(&mut cx, ids!(overview_history)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(overview_empty)).visible());
    {
        let table = app.table(&mut cx);
        let resolved_table = table.borrow::<ResourceTable>().ok_or("missing table")?;
        assert_eq!(resolved_table.loaded_rows(), &[row("a")]);
    }
    load(&mut app, &mut cx, vec![row("a"), row("b")]);
    app.sync_inventory_panels(&mut cx);
    app.request_more(&mut cx);
    assert_eq!(label(&app, &mut cx, ids!(overview_total)), "2");
    assert!(app.ui.widget(&mut cx, ids!(overview_history)).visible());
    assert!(!label(&app, &mut cx, ids!(overview_scope)).contains("unavailable"));
    Ok(())
}

#[test]
fn filter_picker_pages_through_facets_and_applies_a_row_from_the_new_page() -> TestResult {
    let (mut cx, mut app) = app()?;
    let rows: Vec<Row> = (0..10)
        .map(|index| {
            let mut resource = row(&format!("{index:02}"));
            resource.account = format!("account-{index:02}");
            resource
        })
        .collect();
    load(&mut app, &mut cx, rows);
    app.open_command_palette(&mut cx, Some(crate::data::Facet::Account));
    assert_eq!(app.palette_items.len(), 10);
    assert_eq!(
        label(&app, &mut cx, ids!(palette_hint)),
        "1–8 of 10  ·  ↑ ↓ Select  ·  Enter Apply  ·  Esc Close"
    );
    assert!(
        app.ui
            .button(&mut cx, ids!(palette_prev))
            .borrow()
            .is_some_and(|button| !button.enabled())
    );
    assert!(app.ui.button(&mut cx, ids!(palette_next)).visible());

    click(&mut app, &mut cx, ids!(palette_next));
    assert_eq!(
        label(&app, &mut cx, ids!(palette_hint)),
        "9–10 of 10  ·  ↑ ↓ Select  ·  Enter Apply  ·  Esc Close"
    );
    assert!(app.ui.button(&mut cx, ids!(palette_prev)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(palette_slot_2)).visible());
    click(&mut app, &mut cx, ids!(palette_prev));
    assert_eq!(
        label(&app, &mut cx, ids!(palette_hint)),
        "1–8 of 10  ·  ↑ ↓ Select  ·  Enter Apply  ·  Esc Close"
    );
    click(&mut app, &mut cx, ids!(palette_next));
    let picked = match app.palette_items.get(8) {
        Some(crate::palette::PaletteItem::Filter { value, .. }) => value.clone(),
        other => {
            return Err(format!("second page did not contain an account filter: {other:?}").into());
        }
    };

    click(&mut app, &mut cx, ids!(palette_row_0));
    assert!(!app.palette_open(&mut cx));
    assert_eq!(app.view_mode, ViewMode::Table);
    assert_eq!(
        app.filter(&mut cx).account.as_deref(),
        Some(picked.as_str())
    );
    Ok(())
}

#[test]
fn folded_overview_row_only_offers_the_remaining_kinds_in_the_current_scope() -> TestResult {
    let (mut cx, mut app) = app()?;
    let rows = (0..12)
        .map(|i| {
            let mut resource = row(&i.to_string());
            resource.kind = format!("AWS::Demo::Entry{i:02}");
            resource
        })
        .collect();
    load(&mut app, &mut cx, rows);
    click(&mut app, &mut cx, ids!(overview_tab));
    assert_eq!(label(&app, &mut cx, ids!(overview_kind_7_count)), "5");
    click(&mut app, &mut cx, ids!(overview_kind_7));
    assert!(app.palette_open(&mut cx));
    assert_eq!(app.palette_items.len(), 5);
    assert_eq!(
        label(&app, &mut cx, ids!(palette_heading)),
        "Other resource kinds"
    );
    click(&mut app, &mut cx, ids!(palette_row_0));
    assert_eq!(app.view_mode, ViewMode::Table);
    assert_eq!(
        app.filter(&mut cx).kind.as_deref(),
        Some("AWS::Demo::Entry07")
    );
    Ok(())
}

#[test]
fn the_tags_screen_draws_a_visible_row_for_every_loaded_tag() -> TestResult {
    let (mut cx, mut app) = app()?;
    let mut resource = row("tagged");
    for (key, value) in [("Environment", "staging"), ("Owner", "platform")] {
        resource.tags.push(inventory_read::model::ResourceTag {
            key: key.into(),
            value: value.into(),
        });
    }
    load(&mut app, &mut cx, vec![resource]);
    click(&mut app, &mut cx, ids!(tags_tab));
    let panel = app.ui.widget(&mut cx, ids!(tags_panel));
    let (_pass, _list) = draw_controls(panel.clone(), &mut cx, dvec2(1_280.0, 730.0));
    let list = panel.portal_list(&mut cx, ids!(tag_list));
    let list_rect = list.area().rect(&cx);
    for position in 0..2 {
        let (_, item) = list
            .get_item(position)
            .ok_or("a loaded tag has no drawn row")?;
        let row_rect = item.area().rect(&cx);
        assert!(row_rect.size.y > 0.0);
        assert!(row_rect.pos.y >= list_rect.pos.y);
        assert!(row_rect.pos.y + row_rect.size.y <= list_rect.pos.y + list_rect.size.y);
    }
    Ok(())
}

#[test]
fn tags_distinguish_partial_pages_failed_loads_and_a_complete_empty_result() -> TestResult {
    let (mut cx, mut app) = app()?;
    let mut resource = row("tagged");
    resource.tags.push(inventory_read::model::ResourceTag {
        key: "Environment".into(),
        value: "staging".into(),
    });
    load(&mut app, &mut cx, vec![resource.clone()]);
    click(&mut app, &mut cx, ids!(overview_tab));
    click(&mut app, &mut cx, ids!(overview_browse_tags));
    assert_eq!(app.view_mode, ViewMode::Tags);
    assert_eq!(
        label(&app, &mut cx, ids!(tags_results)),
        "1 tag combination"
    );
    assert!(label(&app, &mut cx, ids!(tags_summary)).contains("Some tags may be missing"));
    assert!(app.ui.widget(&mut cx, ids!(tags_table)).visible());
    app.table(&mut cx)
        .borrow_mut::<ResourceTable>()
        .ok_or("missing table")?
        .apply_snapshot(&mut cx, Counts::default(), vec![resource], 2, true, None);
    app.sync_inventory_panels(&mut cx);
    assert!(!app.ui.widget(&mut cx, ids!(tags_table)).visible());
    assert!(label(&app, &mut cx, ids!(tags_empty)).contains("Loading"));
    // With no worker, requesting the next page fails before a PageMore event.
    app.request_more(&mut cx);
    assert!(label(&app, &mut cx, ids!(tags_empty)).contains("Couldn’t load tags"));
    assert!(!app.ui.widget(&mut cx, ids!(tags_summary)).visible());
    load(&mut app, &mut cx, vec![row("untagged")]);
    app.sync_inventory_panels(&mut cx);
    assert!(label(&app, &mut cx, ids!(tags_empty)).contains("No tags were recorded"));
    assert!(label(&app, &mut cx, ids!(tags_summary)).contains("0 of 1 resource"));
    Ok(())
}

fn filter_region(app: &mut App, cx: &mut Cx) -> Filter {
    let unfiltered = app.filter(cx);
    let filtered = Filter {
        region: Some("us-east-1".to_owned()),
        ..unfiltered.clone()
    };
    gated(app, |item_app| {
        item_app.request_filter(cx, filtered.clone());
    });
    assert_eq!(app.filter(cx), filtered);
    unfiltered
}

#[test]
fn showing_all_resources_from_tags_clears_filters_and_stays_on_tags() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("a")]);
    click(&mut app, &mut cx, ids!(tags_tab));
    let unfiltered = filter_region(&mut app, &mut cx);
    click(&mut app, &mut cx, ids!(tags_show_all));
    assert_eq!(app.filter(&mut cx), unfiltered);
    assert_eq!(app.view_mode, ViewMode::Tags);
    Ok(())
}

#[test]
fn refresh_clears_filters_only_for_the_deployed_inventory_table() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("a")]);
    click(&mut app, &mut cx, ids!(tags_tab));
    let unfiltered = filter_region(&mut app, &mut cx);
    let filtered = app.filter(&mut cx);
    click(&mut app, &mut cx, ids!(refresh_button));
    assert_eq!(app.filter(&mut cx), filtered);
    click(&mut app, &mut cx, ids!(table_tab));
    assert_eq!(app.view_mode, ViewMode::Table);
    click(&mut app, &mut cx, ids!(refresh_button));
    let expected = if crate::data::deployed_only() {
        unfiltered
    } else {
        filtered
    };
    assert_eq!(app.filter(&mut cx), expected);
    Ok(())
}

#[test]
fn tags_screen_reports_stored_types_with_no_tag_source_as_not_collected() -> TestResult {
    let (mut cx, mut app) = app()?;
    let mut lambda = row("function");
    lambda.kind = "AWS::Lambda::Function".into();
    let mut ec2 = row("instance");
    ec2.kind = "AWS::EC2::Instance".into();
    load(&mut app, &mut cx, vec![lambda, ec2]);
    if let Some(mut table) = app.table(&mut cx).borrow_mut::<ResourceTable>() {
        table.apply_estate(
            &mut cx,
            Estate {
                unsourced_tag_kinds: Some(vec!["AWS::Lambda::Function".into()]),
                ..Estate::default()
            },
            None,
        );
    }
    click(&mut app, &mut cx, ids!(overview_tab));
    click(&mut app, &mut cx, ids!(overview_browse_tags));
    assert_eq!(app.view_mode, ViewMode::Tags);
    let note = label(&app, &mut cx, ids!(tags_unsourced));
    assert!(
        note.contains("AWS::Lambda::Function"),
        "the unsourced kind must be named: {note}"
    );
    assert!(
        !note.contains("AWS::EC2::Instance"),
        "sourced kinds must not be reported: {note}"
    );
    assert!(note.contains("AWS::Lambda::Function"));
    Ok(())
}

#[test]
fn tags_screen_draws_unsourced_note_wrapping_all_twelve_types_and_tag_table_rows() -> TestResult {
    use inventory_read::model::ResourceTag;
    let (mut cx, mut app) = app()?;
    let mut rows = Vec::new();
    for index in 1..=12 {
        let mut resource = row(&format!("type{index:02}"));
        resource.kind = format!("AWS::Unseen::Type{index:02}");
        resource.tags.push(inventory_read::model::ResourceTag {
            key: "Owner".into(),
            value: "platform".into(),
        });
        rows.push(resource);
    }
    load(&mut app, &mut cx, rows);
    if let Some(mut table) = app.table(&mut cx).borrow_mut::<ResourceTable>() {
        table.apply_estate(
            &mut cx,
            Estate {
                unsourced_tag_kinds: Some(
                    (1..=12)
                        .map(|index| format!("AWS::Unseen::Type{index:02}"))
                        .collect(),
                ),
                ..Estate::default()
            },
            None,
        );
    }
    click(&mut app, &mut cx, ids!(tags_tab));
    let panel = app.ui.widget(&mut cx, ids!(tags_panel));
    let (_pass, _list) = draw_controls(panel.clone(), &mut cx, dvec2(1_280.0, 730.0));
    let note = label(&app, &mut cx, ids!(tags_unsourced));
    for index in 1..=12 {
        assert!(
            note.contains(&format!("AWS::Unseen::Type{index:02}")),
            "every unsourced type must be reachable in the note: {note}"
        );
    }
    let note_rect = app.ui.widget(&mut cx, ids!(tags_unsourced)).area().rect(&cx);
    assert!(
        note_rect.pos.y + note_rect.size.y > 100.0,
        "unsourced note must sit below the 40px header and wrap past it, got pos.y {} height {}",
        note_rect.pos.y,
        note_rect.size.y
    );
    let list = panel.portal_list(&mut cx, ids!(tag_list));
    let list_rect = list.area().rect(&cx);
    let (_pass, item) = list
        .get_item(0)
        .ok_or("tag table has no drawn row")?;
    let row_rect = item.area().rect(&cx);
    assert!(row_rect.size.y > 0.0);
    assert!(row_rect.pos.y >= list_rect.pos.y);
    assert!(row_rect.pos.y + row_rect.size.y <= list_rect.pos.y + list_rect.size.y);
    Ok(())
}

#[test]
fn tags_screen_hides_the_unsourced_note_when_every_stored_type_has_a_source() -> TestResult {
    let (mut cx, mut app) = app()?;
    let mut ec2 = row("instance");
    ec2.kind = "AWS::EC2::Instance".into();
    load(&mut app, &mut cx, vec![ec2]);
    if let Some(mut table) = app.table(&mut cx).borrow_mut::<ResourceTable>() {
        table.apply_estate(
            &mut cx,
            Estate {
                unsourced_tag_kinds: Some(Vec::new()),
                ..Estate::default()
            },
            None,
        );
    }
    click(&mut app, &mut cx, ids!(overview_tab));
    click(&mut app, &mut cx, ids!(overview_browse_tags));
    assert_eq!(app.view_mode, ViewMode::Tags);
    assert!(!app.ui.widget(&mut cx, ids!(tags_unsourced)).visible());
    Ok(())
}

#[test]
fn drilling_two_overview_tags_preserves_the_first_and_can_clear_only_tags() -> TestResult {
    use inventory_read::model::ResourceTag;
    let (mut cx, mut app) = app()?;
    let mut resource = row("a");
    resource.tags = [("owner", "team"), ("stage", "demo")]
        .map(|(key, value)| ResourceTag {
            key: key.into(),
            value: value.into(),
        })
        .into();
    load(&mut app, &mut cx, vec![resource.clone()]);
    click(&mut app, &mut cx, ids!(overview_tab));
    click(&mut app, &mut cx, ids!(overview_kind_0));
    for button in [ids!(overview_tag_0), ids!(overview_tag_1)] {
        load(&mut app, &mut cx, vec![resource.clone()]);
        click(&mut app, &mut cx, ids!(overview_tab));
        click(&mut app, &mut cx, button);
    }
    assert_eq!(app.filter(&mut cx).tags().count(), 2);
    assert_eq!(
        label(&app, &mut cx, ids!(active_tags_label)),
        "owner=team  ·  stage=demo"
    );
    click(&mut app, &mut cx, ids!(remove_last_tag));
    assert_eq!(label(&app, &mut cx, ids!(active_tags_label)), "owner=team");
    click(&mut app, &mut cx, ids!(clear_tags));
    let filter = app.filter(&mut cx);
    assert_eq!(filter.tags().count(), 0);
    assert_eq!(filter.kind, Some(resource.kind));
    assert!(!app.ui.widget(&mut cx, ids!(active_tags_bar)).visible());
    Ok(())
}

#[test]
fn commands_wrap_across_pages_and_fit_reveals_the_estate() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("one")]);
    click(&mut app, &mut cx, ids!(command_search));
    assert!(app.palette_open(&mut cx));
    assert!(app.ui.button(&mut cx, ids!(palette_next)).visible());
    app.handle_palette_key(&mut cx, KeyCode::ArrowUp);
    assert_eq!(
        app.palette_cursor,
        crate::palette::PaletteAction::ALL.len() - 1
    );
    app.handle_palette_key(&mut cx, KeyCode::ReturnKey);
    assert!(!app.palette_open(&mut cx));
    assert_eq!(app.view_mode, ViewMode::Estate);
    assert!(app.ui.widget(&mut cx, ids!(estate_pane)).visible());
    Ok(())
}

#[test]
fn search_shortcut_closes_sql_and_graph_back_without_history_restores_the_table() -> TestResult {
    let (mut cx, mut app) = app()?;
    load(&mut app, &mut cx, vec![row("one")]);
    app.sync_view(&mut cx);
    click(&mut app, &mut cx, ids!(sql_toggle));
    assert!(app.sql_action.is_open());
    app.focus_resource_search(&mut cx);
    assert!(!app.sql_action.is_open());
    assert!(app.ui.widget(&mut cx, ids!(table_pane)).visible());
    app.set_view_mode(&mut cx, ViewMode::Graph);
    assert_eq!(app.ui.button(&mut cx, ids!(map_back)).text(), "Inventory");
    click(&mut app, &mut cx, ids!(map_back));
    assert_eq!(app.view_mode, ViewMode::Table);
    assert!(app.ui.widget(&mut cx, ids!(table_pane)).visible());
    assert!(!app.ui.widget(&mut cx, ids!(graph_pane)).visible());
    Ok(())
}

#[test]
fn given_endpoints_without_a_database_when_the_comparison_path_launches_then_the_status_reports_no_database()
-> TestResult {
    let (mut cx, mut app) = app()?;
    app.topology_path.update(endpoint("a"), true);
    app.topology_path.update(endpoint("b"), false);
    app.comparison_path_queued = true;
    assert!(app.topology_path.can_search());
    app.launch_comparison_path();
    assert_eq!(
        app.topology_path.status(),
        crate::topology_path::PORTABLE_PATH_MESSAGE
    );
    assert_eq!(
        app.topology_path.status(),
        "No database is configured, so the path was not searched."
    );
    assert!(app.topology_path.result_is_none());
    assert!(!app.comparison_path_queued);
    Ok(())
}

#[test]
fn given_no_queued_path_when_launch_comparison_path_runs_then_the_status_is_unchanged() -> TestResult
{
    let (mut cx, mut app) = app()?;
    assert!(!app.comparison_path_queued);
    let before = app.topology_path.status().to_owned();
    app.launch_comparison_path();
    assert_eq!(app.topology_path.status(), before);
    assert!(app.topology_path.portable_note.is_none());
    Ok(())
}

#[path = "ontology_panel_tests.rs"]
mod ontology_panel;

#[path = "workspace_tests/resource_surfaces.rs"]
mod resource_surfaces;
