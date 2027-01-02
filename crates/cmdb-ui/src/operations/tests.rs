use super::*;
use cmdb_ui::freshness::FreshnessRow;
use cmdb_view::ServiceWait;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const UNREACHABLE_DB: &str = "postgres://nobody@127.0.0.1:1/absent?sslmode=invalid";

fn row(outcome: &'static str) -> FreshnessRow {
    FreshnessRow {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        service: "ec2".to_owned(),
        operation: "DescribeVpcs".to_owned(),
        sweep_id: "sweep-1".to_owned(),
        has_parent: false,
        scope: "111111111111/us-east-1 ec2:DescribeVpcs".to_owned(),
        outcome,
        issue: None,
        age_ms: 60_000,
        age: "1m".to_owned(),
        last_complete: "never".to_owned(),
    }
}

fn report(view: QueueView, rows: usize, matching: u64, total: u64) -> OperationsReport {
    OperationsReport {
        freshness: FreshnessPanel {
            summary: String::new(),
            total_scopes: total,
            matching_scopes: matching,
            counts: ScopeOutcomeCounts::default(),
            skipped_regions: 0,
            dns_failures: 0,
            setup_required: 0,
            access_denied: 0,
            rows: vec![row("inaccessible"); rows],
            truncated: matching
                > match u64::try_from(rows) {
                    Ok(rows) => rows,
                    Err(_) => u64::MAX,
                },
        },
        counts: DatabaseCounts::default(),
        lod: LodSummary::default(),
        scan: None,
        view,
    }
}

fn consistent_report(view: QueueView, rows: usize, matching: u64, total: u64) -> OperationsReport {
    let mut value = report(view, rows, matching, total);
    value.freshness.counts.complete = total;
    value
}

fn view(filter: OutcomeFilter, search: &str) -> QueueView {
    QueueView {
        filter,
        search: search.to_owned(),
        stale_only: false,
    }
}

#[test]
fn every_filter_maps_to_the_stored_outcome_it_names() {
    assert_eq!(OutcomeFilter::All.selection(), ScopeOutcomeSelection::All);
    assert_eq!(
        OutcomeFilter::Excluded.selection(),
        ScopeOutcomeSelection::Excluded
    );
    assert_eq!(
        OutcomeFilter::DnsFailure.selection(),
        ScopeOutcomeSelection::DnsFailure
    );
    assert_eq!(
        OutcomeFilter::FailedOrPartial.selection(),
        ScopeOutcomeSelection::FailedOrPartial
    );
    for (filter, outcome) in [
        (OutcomeFilter::Complete, ScopeOutcome::Complete),
        (OutcomeFilter::Partial, ScopeOutcome::Partial),
        (OutcomeFilter::Inaccessible, ScopeOutcome::Inaccessible),
        (OutcomeFilter::Unsupported, ScopeOutcome::Unsupported),
        (OutcomeFilter::Failed, ScopeOutcome::Failed),
        (OutcomeFilter::Unobserved, ScopeOutcome::Unobserved),
    ] {
        assert_eq!(filter.selection(), ScopeOutcomeSelection::Only(outcome));
        assert_eq!(filter.qualifier(), outcome.as_str());
    }
}

#[test]
fn outcome_breakdown_covers_each_stored_outcome() {
    let counts = ScopeOutcomeCounts {
        complete: 1,
        partial: 2,
        inaccessible: 3,
        unsupported: 4,
        failed: 5,
        unobserved: 6,
    };
    assert_eq!(outcome_count(&counts, OutcomeFilter::Complete), 1);
    assert_eq!(outcome_count(&counts, OutcomeFilter::Partial), 2);
    assert_eq!(outcome_count(&counts, OutcomeFilter::Inaccessible), 3);
    assert_eq!(outcome_count(&counts, OutcomeFilter::Unsupported), 4);
    assert_eq!(outcome_count(&counts, OutcomeFilter::Failed), 5);
    assert_eq!(outcome_count(&counts, OutcomeFilter::Unobserved), 6);
    assert_eq!(outcome_count(&counts, OutcomeFilter::All), 0);
}

#[test]
fn capped_queue_reports_shown_of_matching_for_the_loaded_outcome() {
    let capped = report(view(OutcomeFilter::FailedOrPartial, ""), 250, 350, 26902);
    assert_eq!(
        queue_status(&capped),
        "Showing the oldest 250 of 350 failed or partial checks"
    );
    let everything = report(view(OutcomeFilter::All, ""), 250, 26902, 26902);
    assert_eq!(
        queue_status(&everything),
        "Showing the oldest 250 of 26,902 checks"
    );
    let complete = report(view(OutcomeFilter::Failed, ""), 32, 32, 26902);
    assert_eq!(queue_status(&complete), "32 failed checks · oldest first");
}

#[test]
fn empty_search_names_the_loaded_outcome_and_needle() {
    let empty = report(view(OutcomeFilter::Failed, "zzz"), 0, 0, 26902);
    assert_eq!(
        empty_queue(&empty),
        "No failed checks matching “zzz” · clear the search or pick another outcome"
    );
    assert_eq!(
        queue_status(&empty),
        "0 failed checks matching “zzz” · oldest first"
    );
    let none = report(view(OutcomeFilter::FailedOrPartial, ""), 0, 0, 3);
    assert_eq!(
        empty_queue(&none),
        "No failed or partial checks in saved inventory"
    );
    let unswept = report(view(OutcomeFilter::All, ""), 0, 0, 0);
    assert_eq!(empty_queue(&unswept), "No API check results saved");
}

#[test]
fn technical_summary_distinguishes_skipped_checks_from_regions() {
    let summary = api_checks_summary(Some(&mixed_report()), &OperationsState::Ready);
    assert!(summary.contains("139 API checks"));
    assert!(summary.contains("intentionally skipped checks"));
}

#[test]
fn api_check_summary_separates_truncated_queue_and_stale_or_failed_reports() {
    let value = consistent_report(view(OutcomeFilter::All, ""), 250, 26902, 26902);
    let summary = api_checks_summary(Some(&value), &OperationsState::Ready);
    assert!(summary.contains("26,902 API checks across services and regions"));
    assert!(summary.contains("Queue shows 250 matching rows"));
    assert!(!summary.contains("Last loaded report"));

    let next_summary = api_checks_summary(
        Some(&value),
        &OperationsState::Error("refresh failed".to_owned()),
    );
    assert!(next_summary.starts_with("Last loaded report: 26,902 API checks"));
    assert!(next_summary.contains("Latest refresh failed"));

    let unavailable = api_checks_summary(None, &OperationsState::Error("offline".to_owned()));
    assert!(unavailable.contains("unavailable"));
}

#[test]
fn api_check_summary_with_inconsistent_outcomes_does_not_show_a_total() {
    let value = report(view(OutcomeFilter::All, ""), 0, 0, 26902);
    assert_eq!(
        api_checks_summary(Some(&value), &OperationsState::Ready),
        "API check total unavailable because saved outcome counts do not reconcile."
    );
}

fn mixed_report() -> OperationsReport {
    let mut value = report(QueueView::default(), 1, 6, 139);
    let checks = &mut value.freshness;
    *checks.rows.first_mut().expect("one failure") = row("failed");
    checks.counts = ScopeOutcomeCounts {
        complete: 100,
        partial: 2,
        inaccessible: 10,
        unsupported: 3,
        failed: 4,
        unobserved: 20,
    };
    checks.skipped_regions = 12;
    checks.dns_failures = 5;
    checks.setup_required = 6;
    checks.access_denied = 3;
    value
}

#[test]
fn inconsistent_or_overlapping_totals_are_not_presented_as_successes_or_zeros() {
    let mut checks = mixed_report().freshness;
    checks.total_scopes = 138;
    assert!(check_summary(&checks).is_none());
    checks.total_scopes = 139;
    checks.dns_failures = 9;
    assert!(check_summary(&checks).is_none());
    checks.dns_failures = 5;
    checks.access_denied = 5;
    assert!(check_summary(&checks).is_none());
    checks.access_denied = 3;
    checks.counts.complete = u64::MAX;
    assert!(check_summary(&checks).is_none());
}

#[test]
fn deployed_footprint_counts_distinct_accounts_and_regions_including_global() {
    let estate = crate::data::Estate {
        nodes: std::sync::Arc::new(vec![
            crate::data::Row {
                account: "111111111111".to_owned(),
                region: "us-east-1".to_owned(),
                key: "a".to_owned(),
                ..crate::data::Row::default()
            },
            crate::data::Row {
                account: "111111111111".to_owned(),
                region: "global".to_owned(),
                key: "b".to_owned(),
                ..crate::data::Row::default()
            },
            crate::data::Row {
                account: "222222222222".to_owned(),
                region: "global".to_owned(),
                key: "c".to_owned(),
                ..crate::data::Row::default()
            },
        ]),
        edges: vec![crate::data::Edge {
            from: "a".to_owned(),
            to: "b".to_owned(),
            label: "references".to_owned(),
            provenance: "test".to_owned(),
        }],
        ..crate::data::Estate::default()
    };
    assert_eq!(
        deployed_footprint(&estate, false),
        DeployedFootprint {
            resources: Some(3),
            accounts: Some(2),
            regions: Some(2),
            relationships: Some(1),
            connected: Some(2),
            isolated: Some(1),
            partial: false,
        }
    );
}

#[test]
fn errored_deployed_estate_keeps_loaded_node_counts_and_hides_unknown_relationship_counts() {
    let estate = crate::data::Estate {
        nodes: std::sync::Arc::new(vec![crate::data::Row {
            account: "111111111111".to_owned(),
            region: "global".to_owned(),
            key: "a".to_owned(),
            ..crate::data::Row::default()
        }]),
        ..crate::data::Estate::default()
    };
    assert_eq!(
        deployed_footprint(&estate, true),
        DeployedFootprint {
            resources: Some(1),
            accounts: Some(1),
            regions: Some(1),
            relationships: None,
            connected: None,
            isolated: None,
            partial: true,
        }
    );
    assert_eq!(
        deployed_footprint(&crate::data::Estate::default(), true),
        DeployedFootprint {
            resources: None,
            accounts: None,
            regions: None,
            relationships: None,
            connected: None,
            isolated: None,
            partial: true,
        }
    );
}

#[test]
fn truncated_deployed_relationships_are_not_shown_as_complete_counts() {
    let estate = crate::data::Estate {
        nodes: std::sync::Arc::new(vec![crate::data::Row {
            account: "111111111111".to_owned(),
            region: "global".to_owned(),
            key: "a".to_owned(),
            ..crate::data::Row::default()
        }]),
        edges_truncated: true,
        ..crate::data::Estate::default()
    };
    let footprint = deployed_footprint(&estate, false);
    assert_eq!(footprint.resources, Some(1));
    assert_eq!(footprint.accounts, Some(1));
    assert_eq!(footprint.regions, Some(1));
    assert_eq!(footprint.relationships, None);
    assert_eq!(footprint.connected, None);
    assert_eq!(footprint.isolated, None);
    assert!(footprint.partial);
}

#[test]
fn stale_filter_uses_matching_count_across_all_pages() {
    let view = QueueView {
        stale_only: true,
        ..view(OutcomeFilter::All, "")
    };
    let capped = report(view.clone(), 250, 350, 26902);
    assert_eq!(
        queue_status(&capped),
        "Showing the oldest 250 of 350 checks older than 7 days"
    );
    assert_eq!(
        queue_status(&report(view, 1, 1, 26902)),
        "1 check older than 7 days · oldest first"
    );
}

#[test]
fn stale_filter_empty_state_explains_the_cutoff_and_search() {
    let empty = report(
        QueueView {
            stale_only: true,
            ..view(OutcomeFilter::All, "ec2")
        },
        0,
        4,
        26902,
    );
    assert_eq!(
        empty_queue(&empty),
        "No checks older than 7 days matching “ec2” · clear the search or pick another outcome"
    );
}

#[test]
fn worker_queue_distinguishes_full_from_disconnect() -> Result<(), &'static str> {
    let (commands, queued) = mpsc::sync_channel(1);
    let worker = OperationsWorker {
        commands,
        results: None,
        thread: None,
        cancel: Arc::new(Notify::new()),
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    let old = view(OutcomeFilter::All, "old");
    let new = view(OutcomeFilter::Failed, "new");
    worker
        .refresh("A".to_owned(), 1, old)
        .map_err(|_| "first refresh rejected")?;
    assert!(matches!(
        worker.refresh("B".to_owned(), 2, new.clone()),
        Err(TrySendError::Full(Command::Refresh { request: 2, .. }))
    ));
    let command = queued.try_recv().map_err(|_| "first refresh lost")?;
    assert!(matches!(command, Command::Refresh { request: 1, .. }));
    worker
        .refresh("B".to_owned(), 2, new)
        .map_err(|_| "latest refresh was not admitted after dequeue")?;
    let resolved_command = queued.try_recv().map_err(|_| "latest refresh lost")?;
    assert!(matches!(
        resolved_command,
        Command::Refresh { request: 2, target, view }
            if target == "B" && view.search == "new"
    ));
    drop(queued);
    assert!(matches!(
        worker.refresh("B".to_owned(), 3, QueueView::default()),
        Err(TrySendError::Disconnected(_))
    ));
    Ok(())
}

mod native_frame {
    use super::*;
    use makepad_widgets::makepad_draw::cx_draw::CxDraw;
    use makepad_widgets::test_cx::{PooledCx, checkout_test_cx};
    use std::cell::Cell;

    const WINDOW: WindowId = WindowId(1, 1);
    const SIZE: Vec2d = Vec2d {
        x: 1000.0,
        y: 900.0,
    };

    struct Scene {
        cx: PooledCx,
        root: WidgetRef,
        pass: DrawPass,
        list: DrawList2d,
        time: f64,
        events: SyncSender<ResultEvent>,
        _commands: Receiver<Command>,
    }

    impl Scene {
        fn new() -> Self {
            let mut cx = checkout_test_cx(|vm| {
                makepad_widgets::script_mod(vm);
                crate::symmetry::script_mod(vm);
                crate::templates::script_mod(vm);
                super::super::script_mod(vm);
            });
            cx.with_vm(|vm| vm.capture_errors());
            let root = cx.with_vm(|vm| {
                let value = script_eval!(vm, {
                    use mod.prelude.widgets.*
                    use mod.widgets.*
                    OperationsPanel{width: Fill height: Fill}
                });
                WidgetRef::script_from_value(vm, value)
            });
            let errors = cx.with_vm(|vm| vm.take_errors());
            assert!(errors.is_empty(), "{errors:?}");
            let pass = DrawPass::new(&mut cx);
            let list = DrawList2d::new(&mut cx);
            let (events, results) = mpsc::sync_channel(1);
            let (commands, command_rx) = mpsc::sync_channel(1);
            root.borrow_mut::<OperationsPanel>().expect("panel").worker = Some(OperationsWorker {
                commands,
                results: Some(results),
                thread: None,
                cancel: Arc::new(Notify::new()),
                cancelled: Arc::new(AtomicBool::new(false)),
            });
            Self {
                cx,
                root,
                pass,
                list,
                time: 0.0,
                events,
                _commands: command_rx,
            }
        }

        fn details() -> Self {
            let mut scene = Self::new();
            scene
                .root
                .borrow_mut::<OperationsPanel>()
                .expect("panel")
                .set_technical(&mut scene.cx, true);
            scene
        }

        fn click_control(&mut self, id: &[LiveId]) {
            let control = self.root.widget(&self.cx, id);
            let rect = control.area().rect(&self.cx);
            assert!(control.visible() && rect.size.x > 0.0 && rect.size.y > 0.0);
            assert_eq!(self.click(rect.center()), None);
            self.draw();
        }

        fn apply(&mut self, request: u64, result: Result<OperationsReport, String>) {
            self.root
                .borrow_mut::<OperationsPanel>()
                .expect("panel")
                .in_flight = Some(request);
            self.events
                .try_send(ResultEvent { request, result })
                .expect("scripted report");
            self.root
                .handle_event(&mut self.cx, &Event::Signal, &mut Scope::empty());
        }

        fn tick(&mut self) {
            self.time += 1000.0;
            self.root.handle_event(
                &mut self.cx,
                &Event::Timer(TimerEvent {
                    time: None,
                    timer_id: self
                        .root
                        .borrow_mut::<OperationsPanel>()
                        .expect("panel")
                        .scan_timer
                        .0,
                }),
                &mut Scope::empty(),
            );
            self.draw();
        }

        fn scan_labels(&mut self) -> (String, String, String) {
            let panel = self.root.borrow_mut::<OperationsPanel>().expect("panel");
            (
                panel
                    .view
                    .label(&mut self.cx, ids!(ops_scan_headline))
                    .text(),
                panel.view.label(&mut self.cx, ids!(ops_scan_counts)).text(),
                panel
                    .view
                    .label(&mut self.cx, ids!(ops_scan_waiting))
                    .text(),
            )
        }

        fn draw(&mut self) {
            self.pass.set_size(&mut self.cx, SIZE);
            let event = DrawEvent::default();
            let mut draw = CxDraw::new(&mut self.cx, &event);
            let mut cx = Cx2d::new(&mut draw);
            cx.begin_pass(&self.pass, None);
            self.list.begin_always(&mut cx);
            cx.begin_root_turtle(SIZE, Layout::flow_down());
            self.root.draw_all(&mut cx, &mut Scope::empty());
            cx.end_pass_sized_turtle();
            self.list.end(&mut cx);
            cx.end_pass(&self.pass);
        }

        fn shown(&mut self) -> (String, Vec2d) {
            let panel = self.root.borrow_mut::<OperationsPanel>().expect("panel");
            let list = panel.view.portal_list(&mut self.cx, ids!(queue));
            let (_, item) = list.get_item(0).expect("drawn slot 0");
            let name = item.label(&mut self.cx, ids!(scope_title)).text();
            let rect = item
                .button(&mut self.cx, ids!(open_scope))
                .area()
                .rect(&self.cx);
            assert!(rect.size.x > 0.0 && rect.size.y > 0.0, "{rect:?}");
            (name, rect.pos + rect.size * 0.5)
        }

        fn shown_status(&mut self) -> (String, String, String, String) {
            let panel = self.root.borrow_mut::<OperationsPanel>().expect("panel");
            let list = panel.view.portal_list(&mut self.cx, ids!(queue));
            let (_, item) = list.get_item(0).expect("drawn slot 0");
            (
                item.label(&mut self.cx, ids!(issue_label)).text(),
                item.label(&mut self.cx, ids!(outcome_label)).text(),
                item.label(&mut self.cx, ids!(age_label)).text(),
                item.label(&mut self.cx, ids!(scope_meta)).text(),
            )
        }

        fn footprint(&mut self) -> [String; 5] {
            let panel = self.root.borrow_mut::<OperationsPanel>().expect("panel");
            [
                panel.view.label(&mut self.cx, ids!(ops_resources)).text(),
                panel
                    .view
                    .label(&mut self.cx, ids!(ops_accounts_regions))
                    .text(),
                panel.view.label(&mut self.cx, ids!(ops_edges)).text(),
                panel.view.label(&mut self.cx, ids!(ops_connected)).text(),
                panel.view.label(&mut self.cx, ids!(ops_isolated)).text(),
            ]
        }

        fn key(&mut self, down: bool) -> Option<OperationsAction> {
            let key = KeyEvent {
                key_code: KeyCode::Space,
                ..KeyEvent::default()
            };
            let event = if down {
                Event::KeyDown(key)
            } else {
                Event::KeyUp(key)
            };
            let actions = self.cx.capture_actions(|cx| {
                self.root.handle_event(cx, &event, &mut Scope::empty());
            });
            self.root
                .borrow_mut::<OperationsPanel>()
                .expect("panel")
                .handle_actions(&mut self.cx, &actions)
        }

        fn focus_slot_zero(&mut self) {
            let panel = self.root.borrow_mut::<OperationsPanel>().expect("panel");
            let (_, item) = panel
                .view
                .portal_list(&self.cx, ids!(queue))
                .get_item(0)
                .expect("drawn slot 0");
            let button = item.button(&self.cx, ids!(open_scope));
            let area = button.area();
            drop(panel);
            let prev = self.cx.key_focus();
            self.cx.set_key_focus_from_user(area);
            self.cx.action(());
            self.cx.handle_actions();
            let focus = self.cx.key_focus();
            assert!(self.cx.has_key_focus(area));
            if prev != focus {
                self.root.handle_event(
                    &mut self.cx,
                    &Event::KeyFocus(KeyFocusEvent { prev, focus }),
                    &mut Scope::empty(),
                );
            }
        }

        fn set_view(&mut self, view: QueueView) {
            self.root
                .borrow_mut::<OperationsPanel>()
                .expect("panel")
                .set_view(&mut self.cx, view);
        }

        fn click(&mut self, abs: Vec2d) -> Option<OperationsAction> {
            let down = self.press(abs);
            self.release(&down, abs)
        }

        fn press(&mut self, abs: Vec2d) -> Event {
            self.time += 1.0;
            self.cx.fingers.first_mouse_button = Some((MouseButton::PRIMARY, WINDOW));
            let down = Event::MouseDown(MouseDownEvent {
                abs,
                button: MouseButton::PRIMARY,
                window_id: WINDOW,
                modifiers: KeyModifiers::default(),
                handled: Cell::new(Area::Empty),
                time: self.time,
            });
            drop(self.cx.capture_actions(|cx| {
                self.root.handle_event(cx, &down, &mut Scope::empty());
            }));
            down
        }

        fn release(&mut self, down: &Event, abs: Vec2d) -> Option<OperationsAction> {
            self.time += 0.1;
            let up = Event::MouseUp(MouseUpEvent {
                abs,
                button: MouseButton::PRIMARY,
                window_id: WINDOW,
                modifiers: KeyModifiers::default(),
                time: self.time,
            });
            let actions = self.cx.capture_actions(|cx| {
                self.root.handle_event(cx, &up, &mut Scope::empty());
            });
            if let Event::MouseDown(event) = down {
                down.unhandle(&mut self.cx, &event.handled.get());
            }
            self.cx.fingers.first_mouse_button = None;
            self.root
                .borrow_mut::<OperationsPanel>()
                .expect("panel")
                .handle_actions(&mut self.cx, &actions)
        }
    }

    fn styled_row(key: [&str; 4]) -> (OperationsReport, OperationsAction) {
        let [account, region, service, operation] = key.map(str::to_owned);
        let mut value = report(QueueView::default(), 1, 1, 1);
        let row = value.freshness.rows.first_mut().expect("one test row");
        row.scope = format!("{account}/{region} {service}:{operation}");
        row.account.clone_from(&account);
        row.region.clone_from(&region);
        row.service.clone_from(&service);
        row.operation.clone_from(&operation);
        (
            value,
            OperationsAction::OpenScope {
                account,
                region,
                service,
                operation,
            },
        )
    }

    const A: [&str; 4] = ["111111111111", "us-east-1", "ec2", "DescribeVpcs"];
    const B: [&str; 4] = ["222222222222", "us-west-2", "sqs", "ListQueues"];
    const A_LABEL: &str = "111111111111/us-east-1 ec2:DescribeVpcs";
    const B_LABEL: &str = "222222222222/us-west-2 sqs:ListQueues";

    #[test]
    fn summary_counts_all_checks_even_when_only_one_failure_is_in_the_queue() {
        let mut scene = Scene::new();
        scene.apply(1, Ok(mixed_report()));
        scene.draw();
        assert!(scene.root.widget(&scene.cx, ids!(ops_summary)).visible());
        assert!(!scene.root.widget(&scene.cx, ids!(ops_details)).visible());
        for (id, expected) in [
            (ids!(ops_incomplete_count), "27"),
            (ids!(ops_skipped_count), "12"),
            (ids!(ops_success_count), "100"),
            (ids!(ops_denied_count), "3"),
            (ids!(ops_setup_count), "6"),
            (ids!(ops_unavailable_count), "1"),
            (ids!(ops_unsupported_count), "3"),
            (ids!(ops_connection_count), "5"),
            (ids!(ops_failed_partial_count), "6"),
            (ids!(ops_no_result_count), "3"),
        ] {
            assert_eq!(scene.root.label(&scene.cx, id).text(), expected);
        }

        scene.click_control(ids!(ops_technical_details));
        assert!(!scene.root.widget(&scene.cx, ids!(ops_summary)).visible());
        assert!(scene.root.widget(&scene.cx, ids!(ops_details)).visible());
        assert_eq!(scene.shown().0, A_LABEL);
        scene.click_control(ids!(ops_stale));
        let mut filtered = mixed_report();
        filtered.view.stale_only = true;
        filtered.freshness.rows.clear();
        filtered.freshness.matching_scopes = 0;
        filtered.freshness.truncated = false;
        scene.apply(2, Ok(filtered));
        scene.draw();
        scene.click_control(ids!(ops_back_to_summary));
        assert_eq!(
            scene
                .root
                .label(&scene.cx, ids!(ops_incomplete_count))
                .text(),
            "27"
        );
        scene.click_control(ids!(ops_technical_details));
        assert_eq!(
            scene.root.label(&scene.cx, ids!(ops_status)).text(),
            "0 failed or partial checks older than 7 days · oldest first"
        );
        scene
            .root
            .borrow_mut::<OperationsPanel>()
            .expect("panel")
            .activate(&mut scene.cx);
        assert!(scene.root.widget(&scene.cx, ids!(ops_summary)).visible());
        assert!(!scene.root.widget(&scene.cx, ids!(ops_details)).visible());
    }

    #[test]
    fn unsuccessful_reload_marks_previous_results_and_keeps_errors_in_details() {
        let mut scene = Scene::new();
        scene.apply(1, Ok(mixed_report()));
        scene.draw();
        scene.click_control(ids!(refresh_ops));
        let notice = scene.root.label(&scene.cx, ids!(ops_summary_notice));
        assert!(notice.text().contains("Could not reload"));
        scene.apply(2, Err("PostgreSQL unavailable · private-id".to_owned()));
        scene.draw();
        assert!(notice.text().contains("last results"));
        assert!(!notice.text().contains("private-id"));
        assert_eq!(
            scene.root.label(&scene.cx, ids!(ops_success_count)).text(),
            "100"
        );
        scene.click_control(ids!(ops_technical_details));
        assert!(
            scene
                .root
                .label(&scene.cx, ids!(ops_status))
                .text()
                .contains("private-id")
        );
    }

    #[test]
    fn no_report_empty_report_and_deliberate_skips_do_not_imply_missing_information() {
        let mut scene = Scene::new();
        scene.apply(1, Err("PostgreSQL unavailable".to_owned()));
        scene.draw();
        let notice = scene.root.label(&scene.cx, ids!(ops_summary_notice));
        let data = scene.root.widget(&scene.cx, ids!(ops_summary_data));
        assert!(notice.text().contains("Could not load"));
        assert!(!data.visible());
        scene.apply(2, Ok(report(QueueView::default(), 0, 0, 0)));
        assert!(notice.text().contains("No checks"));
        assert!(!data.visible());
        let mut value = report(QueueView::default(), 0, 0, 4);
        value.freshness.counts.unobserved = 4;
        value.freshness.skipped_regions = 4;
        scene.apply(3, Ok(value));
        scene.draw();
        assert!(data.visible());
        assert_eq!(
            scene
                .root
                .label(&scene.cx, ids!(ops_incomplete_count))
                .text(),
            "0"
        );
        assert_eq!(
            scene.root.label(&scene.cx, ids!(ops_skipped_count)).text(),
            "4"
        );
        assert!(!scene.root.widget(&scene.cx, ids!(ops_next_steps)).visible());
    }

    #[test]
    fn slot_zero_after_redraw_opens_new_displayed_identity() {
        let (a, _) = styled_row(A);
        let (b, open_b) = styled_row(B);
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        assert_eq!(ui.shown().0, A_LABEL);
        ui.apply(2, Ok(b));
        ui.draw();
        let (shown, center) = ui.shown();
        assert_eq!(shown, B_LABEL);
        assert_eq!(ui.click(center), Some(open_b));
    }

    #[test]
    fn issue_copy_is_safe_and_keeps_outcome_age_and_completion_visible() {
        let mut value = report(QueueView::default(), 1, 1, 1);
        let row = value.freshness.rows.first_mut().expect("one test row");
        row.outcome = "failed";
        row.issue = Some("HTTP 404".to_owned());
        let mut ui = Scene::details();
        ui.apply(1, Ok(value));
        ui.draw();

        assert_eq!(
            ui.shown_status(),
            (
                "HTTP 404".to_owned(),
                "Failed".to_owned(),
                "1m ago".to_owned(),
                "Never completed · sweep-1".to_owned(),
            )
        );

        ui.apply(2, Ok(report(QueueView::default(), 1, 1, 1)));
        ui.draw();
        let (issue, outcome, _, _) = ui.shown_status();
        assert_eq!(outcome, "Inaccessible");
        assert!(issue.is_empty());
    }

    #[test]
    fn issue_label_is_empty_when_there_is_no_safe_issue() {
        let mut ui = Scene::details();
        ui.apply(1, Ok(report(QueueView::default(), 1, 1, 1)));
        ui.draw();
        assert_eq!(ui.shown_status().0, "");
    }

    #[test]
    fn slot_zero_before_redraw_opens_displayed_identity() {
        let (a, open_a) = styled_row(A);
        let (b, _) = styled_row(B);
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        ui.apply(2, Ok(b));
        let (shown, center) = ui.shown();
        assert_eq!(shown, A_LABEL);
        assert_eq!(ui.click(center), Some(open_a));
    }

    #[test]
    fn same_view_error_retains_displayed_identity() {
        let (a, open_a) = styled_row(A);
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        ui.apply(2, Err("scripted same-view read failure".to_owned()));
        ui.draw();
        let (shown, center) = ui.shown();
        assert_eq!(shown, A_LABEL);
        assert_eq!(ui.click(center), Some(open_a));
    }

    #[test]
    fn different_requested_view_rejects_displayed_old_row() {
        let (a, _) = styled_row(A);
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        ui.set_view(view(OutcomeFilter::Failed, "new filter"));
        let (shown, center) = ui.shown();
        assert_eq!(shown, A_LABEL);
        assert_eq!(ui.click(center), None);
    }

    #[test]
    fn scrolled_slot_uses_absolute_rendered_identity() {
        let (mut a, _) = styled_row(B);
        let (mut b, open_b) = styled_row(B);
        let (exception, open_a) = styled_row(A);
        let decoy = a.freshness.rows.first().expect("decoy row").clone();
        a.freshness.rows = vec![decoy.clone(); 40];
        b.freshness.rows = vec![decoy; 40];
        *a.freshness.rows.get_mut(20).expect("slot 20") = exception
            .freshness
            .rows
            .first()
            .expect("distinct row")
            .clone();
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        {
            let panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
            panel
                .view
                .portal_list(&ui.cx, ids!(queue))
                .set_first_id_and_scroll(20, 0.0);
        }
        ui.draw();
        ui.apply(2, Ok(b));
        let panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
        let list = panel.view.portal_list(&ui.cx, ids!(queue));
        assert!(list.drawn_slot(20).is_some(), "slot after scroll is drawn");
        let (_, widget) = list.get_item(20).expect("slot after scroll");
        assert_eq!(widget.label(&ui.cx, ids!(scope_title)).text(), A_LABEL);
        let rect = widget.button(&ui.cx, ids!(open_scope)).area().rect(&ui.cx);
        drop(panel);
        assert_eq!(ui.click(rect.center()), Some(open_a));
        ui.draw();
        assert_eq!(widget.label(&ui.cx, ids!(scope_title)).text(), B_LABEL);
        assert_eq!(ui.click(rect.center()), Some(open_b));
    }

    #[test]
    fn database_reset_rejects_displayed_old_row() {
        let (a, _) = styled_row(A);
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        ui.root
            .borrow_mut::<OperationsPanel>()
            .expect("panel")
            .set_database(&mut ui.cx, Some("postgresql://unused.invalid/db"));
        let (shown, center) = ui.shown();
        assert_eq!(shown, A_LABEL);
        assert_eq!(ui.click(center), None);
    }

    #[test]
    fn given_a_new_database_when_set_then_stored_record_figures_are_cleared() {
        let (mut a, _) = styled_row(A);
        a.counts.resources = 1_201;
        a.counts.accounts = 3;
        a.counts.regions = 2;
        a.lod.edges = 900;
        a.lod.connected_resources = 800;
        a.lod.isolated_resources = 401;
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        let loaded = ui.footprint();
        assert_eq!(loaded[0], "1,201");
        ui.root
            .borrow_mut::<OperationsPanel>()
            .expect("panel")
            .set_database(&mut ui.cx, Some("postgresql://unused.invalid/other"));
        ui.draw();
        assert_eq!(
            ui.footprint(),
            [NO_FIGURE, "— / —", NO_FIGURE, NO_FIGURE, NO_FIGURE]
        );
    }

    #[test]
    fn given_first_load_pending_when_synced_then_outcome_counts_show_a_dash_not_zero() {
        let mut ui = Scene::details();
        {
            let mut panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
            panel.sync(&mut ui.cx);
        }
        ui.draw();
        let panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
        for id in OUTCOME_COUNTS {
            assert_eq!(panel.view.label(&mut ui.cx, id).text(), NO_FIGURE);
        }
    }

    fn report_with_outcomes(complete: u64, partial: u64) -> OperationsReport {
        let mut value = report(QueueView::default(), 0, partial, complete + partial);
        value.freshness.counts.complete = complete;
        value.freshness.counts.partial = partial;
        value
    }

    fn tile_counts(ui: &mut Scene) -> [String; 6] {
        let panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
        OUTCOME_COUNTS.map(|id| panel.view.label(&mut ui.cx, id).text())
    }

    #[test]
    fn given_reduced_motion_when_a_report_arrives_then_counts_show_their_final_values_at_once() {
        let mut ui = Scene::details();
        ui.root
            .borrow_mut::<OperationsPanel>()
            .expect("panel")
            .set_reduced_motion(&mut ui.cx, true);
        ui.apply(1, Ok(report_with_outcomes(1, 2)));
        ui.draw();
        let [complete, partial, ..] = tile_counts(&mut ui);
        assert_eq!(complete, "1");
        assert_eq!(partial, "2");
        let panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
        assert!(panel.reveal.is_none());
    }

    #[test]
    fn given_a_first_report_when_the_clock_runs_then_counts_climb_from_zero_to_exact_values_and_frames_stop()
     {
        let mut ui = Scene::details();
        ui.apply(1, Ok(report_with_outcomes(1, 2)));
        ui.draw();
        let [complete, partial, ..] = tile_counts(&mut ui);
        assert_eq!((complete.as_str(), partial.as_str()), ("0", "0"));
        {
            let mut panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
            assert_eq!(panel.reveal.map(|reveal| reveal.sweep()), Some(0.0));
            panel.tick(&mut ui.cx, 10.0);
            panel.tick(&mut ui.cx, 10.2);
            assert!(panel.reveal.is_some(), "still short of 0.6s");
            panel.tick(&mut ui.cx, 11.0);
            assert!(panel.reveal.is_none(), "finished reveals request no frame");
            assert_eq!(panel.displayed, Some([1, 2, 0, 0, 0, 0]));
        }
        ui.draw();
        let [next_complete, next_partial, ..] = tile_counts(&mut ui);
        assert_eq!((next_complete.as_str(), next_partial.as_str()), ("1", "2"));
    }

    #[test]
    fn given_an_active_animation_with_no_pending_frame_when_drawn_then_a_frame_is_requested() {
        let mut ui = Scene::details();
        ui.apply(1, Ok(report_with_outcomes(1, 2)));
        {
            let mut panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
            panel.next_frame = NextFrame::default();
        }
        ui.draw();
        let panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
        assert!(panel.reveal.is_some());
        assert_ne!(panel.next_frame, NextFrame::default());
    }

    #[test]
    fn given_a_report_before_the_panel_is_drawn_then_the_clock_starts_at_the_first_frame() {
        let mut ui = Scene::details();
        ui.apply(1, Ok(report_with_outcomes(1, 2)));
        {
            let mut panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
            panel.tick(&mut ui.cx, 100.0);
            assert_eq!(panel.displayed, Some([0; 6]), "no time has passed yet");
            panel.tick(&mut ui.cx, 101.0);
            assert!(panel.reveal.is_none());
            assert_eq!(panel.displayed, Some([1, 2, 0, 0, 0, 0]));
        }
    }

    #[test]
    fn given_a_refresh_with_unchanged_counts_then_no_reveal_runs() {
        let mut ui = Scene::details();
        ui.apply(1, Ok(report_with_outcomes(3, 0)));
        {
            let mut panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
            panel.tick(&mut ui.cx, 10.0);
            panel.tick(&mut ui.cx, 11.0);
            assert!(panel.reveal.is_none(), "first reveal finishes");
        }
        ui.apply(2, Ok(report_with_outcomes(3, 0)));
        ui.draw();
        let panel = ui.root.borrow_mut::<OperationsPanel>().expect("panel");
        assert!(panel.reveal.is_none());
        assert_eq!(panel.displayed, Some([3, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn held_pointer_does_not_open_replacement_row() {
        let (a, _) = styled_row(A);
        let (b, open_b) = styled_row(B);
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        let (shown, center) = ui.shown();
        assert_eq!(shown, A_LABEL);
        let press = ui.press(center);
        ui.apply(2, Ok(b));
        ui.draw();
        assert_eq!(ui.shown(), (B_LABEL.to_owned(), center));
        assert_eq!(ui.release(&press, center), None);
        assert_eq!(ui.click(center), Some(open_b));
    }

    #[test]
    fn held_pointer_does_not_survive_view_aba() {
        let (a, open_a) = styled_row(A);
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        let (shown, center) = ui.shown();
        assert_eq!(shown, A_LABEL);
        let press = ui.press(center);
        ui.set_view(view(OutcomeFilter::Failed, "new filter"));
        ui.set_view(QueueView::default());
        ui.draw();
        assert_eq!(ui.shown(), (A_LABEL.to_owned(), center));
        assert_eq!(ui.release(&press, center), None);
        assert_eq!(ui.click(center), Some(open_a));
    }

    #[test]
    fn held_key_does_not_open_replacement_row() {
        let (a, _) = styled_row(A);
        let (b, open_b) = styled_row(B);
        let mut ui = Scene::details();
        ui.apply(1, Ok(a));
        ui.draw();
        ui.focus_slot_zero();
        assert_eq!(ui.key(true), None);
        ui.apply(2, Ok(b));
        ui.draw();
        assert_eq!(ui.shown().0, B_LABEL);
        assert_eq!(ui.key(false), None);
        ui.focus_slot_zero();
        assert_eq!(ui.key(true), None);
        assert_eq!(ui.key(false), Some(open_b));
    }

    #[test]
    fn given_a_stopped_worker_when_the_operations_panel_polls_then_it_reports_the_stop_and_releases_it()
    -> TestResult {
        let mut scene = Scene::new();
        let mut panel = scene.root.borrow_mut::<OperationsPanel>().expect("panel");
        panel.set_database(&mut scene.cx, Some(UNREACHABLE_DB));
        panel.start_worker_for_test(1 << 20)?;
        assert!(
            panel.stop_worker_thread_for_test(),
            "the panel must still hold the worker whose thread ended"
        );
        panel.poll(&mut scene.cx);
        assert_eq!(
            panel.status_text(),
            "Operations data unavailable · Operations worker stopped"
        );

        assert!(
            panel.worker.is_none(),
            "the panel must release the worker whose thread ended"
        );
        Ok(())
    }

    #[test]
    fn given_a_worker_whose_thread_ended_when_the_operations_panel_refreshes_then_it_replaces_it()
    -> TestResult {
        let mut scene = Scene::new();
        let mut panel = scene.root.borrow_mut::<OperationsPanel>().expect("panel");
        panel.set_database(&mut scene.cx, Some(UNREACHABLE_DB));
        panel.start_worker_for_test(1 << 20)?;
        assert!(panel.stop_worker_thread_for_test());

        panel.refresh(&mut scene.cx);
        assert_eq!(panel.status_text(), "Loading API checks…");
        Ok(())
    }

    #[test]
    fn given_a_refresh_deferred_during_a_load_when_the_worker_dies_then_the_panel_restarts_that_load()
    -> TestResult {
        let mut scene = Scene::new();
        let mut panel = scene.root.borrow_mut::<OperationsPanel>().expect("panel");
        panel.set_database(&mut scene.cx, Some(UNREACHABLE_DB));
        panel.start_worker_for_test(1 << 20)?;

        panel.refresh(&mut scene.cx);
        assert_eq!(panel.next_request, 1, "the first refresh starts one load");
        panel.refresh(&mut scene.cx);
        assert_eq!(panel.next_request, 1, "a refresh during a load starts none");

        assert!(panel.lose_worker_thread_for_test());
        panel.poll(&mut scene.cx);

        assert_eq!(
            panel.in_flight,
            Some(2),
            "the refresh deferred during the dead load must be running once"
        );
        Ok(())
    }

    #[test]
    fn a_running_scan_card_keeps_refreshing_while_the_scan_is_pending() {
        let mut scene = Scene::new();
        let mut value = mixed_report();
        value.scan = Some(ScanProgress {
            sweep_id: "sweep-1".to_owned(),
            account: "111111111111".to_owned(),
            started_at_ms: 1_000,
            ended_at_ms: None,
            ready: 1,
            leased: 1,
            finished: 2,
            waiting_services: 1,
            services: vec![ServiceWait {
                service: "lambda".to_owned(),
                ready: 1,
                leased: 1,
                finished: 0,
            }],
        });
        scene.apply(1, Ok(value));
        scene.draw();
        assert!(scene.root.widget(&scene.cx, ids!(ops_scan_card)).visible());
        let (headline, counts, waiting) = scene.scan_labels();
        assert!(
            headline.starts_with("Scan in progress · 50% complete · "),
            "{headline}"
        );
        assert!(headline.ends_with(" elapsed"), "{headline}");
        assert_eq!(
            counts,
            "2 of 4 checks done · 2 remaining (1 ready, 1 leased)"
        );
        assert_eq!(waiting, "Waiting on lambda (2: 1 ready, 1 leased)");
        let timer = scene
            .root
            .borrow_mut::<OperationsPanel>()
            .expect("panel")
            .scan_timer;
        assert!(!timer.is_empty());
        scene.tick();
        scene.tick();
        let (headline, _, _) = scene.scan_labels();
        assert!(
            headline.starts_with("Scan in progress · 50% complete · "),
            "{headline}"
        );

        let mut finished = mixed_report();
        finished.scan = Some(ScanProgress {
            sweep_id: "sweep-1".to_owned(),
            account: "111111111111".to_owned(),
            started_at_ms: 1_000,
            ended_at_ms: Some(3_000),
            ready: 0,
            leased: 0,
            finished: 4,
            waiting_services: 0,
            services: Vec::new(),
        });
        scene.apply(2, Ok(finished));
        scene.draw();
        assert!(
            scene
                .root
                .borrow_mut::<OperationsPanel>()
                .expect("panel")
                .scan_timer
                .is_empty()
        );
        let (headline, counts, waiting) = scene.scan_labels();
        assert!(headline.starts_with("Scan finished in "), "{headline}");
        assert_eq!(counts, "4 checks done");
        assert_eq!(waiting, "");
    }
}

#[test]
fn sentence_case_capitalizes_first_letter_of_outcome_labels() {
    assert_eq!(sentence_case("failed"), "Failed");
    assert_eq!(sentence_case("inaccessible"), "Inaccessible");
    assert_eq!(sentence_case("partial"), "Partial");
    assert_eq!(sentence_case("complete"), "Complete");
    assert_eq!(sentence_case("unsupported"), "Unsupported");
    assert_eq!(sentence_case("unobserved"), "Unobserved");
    assert_eq!(sentence_case(""), "");
}

#[test]
fn view_phrase_chooses_singular_or_plural_unit() {
    let single = view_phrase(&view(OutcomeFilter::Failed, ""), 1);
    assert_eq!(single, "failed check");
    let plural = view_phrase(&view(OutcomeFilter::Failed, ""), 42);
    assert_eq!(plural, "failed checks");
    let all = view_phrase(&view(OutcomeFilter::All, ""), 100);
    assert_eq!(all, "checks");
}

#[test]
fn view_phrase_includes_search_needle_in_quotes() {
    let search = view_phrase(&view(OutcomeFilter::Failed, "vpc"), 5);
    assert_eq!(search, "failed checks matching “vpc”");
    let all_search = view_phrase(&view(OutcomeFilter::All, "us-east"), 12);
    assert_eq!(all_search, "checks matching “us-east”");
}

#[test]
fn empty_queue_names_specific_outcome_when_total_is_nonzero() {
    let none = report(view(OutcomeFilter::Complete, ""), 0, 0, 3);
    assert_eq!(empty_queue(&none), "No complete checks in saved inventory");
}

#[test]
fn empty_queue_suggests_clearing_search_or_filter_when_searching() {
    let search = report(view(OutcomeFilter::Complete, "vpc"), 0, 0, 3);
    assert_eq!(
        empty_queue(&search),
        "No complete checks matching “vpc” · clear the search or pick another outcome"
    );
}

#[test]
fn given_a_stack_size_the_system_refuses_when_starting_then_the_refusal_is_returned() -> TestResult
{
    let Err(error) = OperationsWorker::start_with_stack(SignalToUI::default(), 1 << 60) else {
        return Err("a refused thread must not start a worker".into());
    };
    let reason = error.strip_prefix("Operations worker could not start · ");
    assert!(
        reason.is_some_and(|item_reason| !item_reason.is_empty()),
        "the refusal must keep the operating system's reason: {error}"
    );
    Ok(())
}

fn first_result<T>(worker: &OperationsWorker, job: impl FnOnce(ResultEvent) -> T) -> TestResult<T> {
    let interval = Duration::from_millis(5);
    let timeout = REPORT_TIMEOUT + Duration::from_secs(5);
    let deadline = std::time::Instant::now() + timeout;
    for _ in 0..poll_budget(timeout, interval) {
        let Ok(event) = worker.try_result() else {
            return Err("the worker stopped before sending a result".into());
        };
        let Some(present_event) = event else {
            if std::time::Instant::now() >= deadline {
                return Err("the worker sent no result before the report timeout".into());
            }
            std::thread::sleep(interval);
            continue;
        };
        return Ok(job(present_event));
    }
    Err("the worker sent no result before the report timeout".into())
}

fn poll_budget(timeout: Duration, interval: Duration) -> u128 {
    timeout.as_millis() / interval.as_millis() + 2
}

#[test]
fn given_a_stack_size_the_system_allows_when_a_refresh_is_queued_then_the_worker_serves_it()
-> TestResult {
    let worker = OperationsWorker::start_with_stack(SignalToUI::default(), 1 << 20)?;
    worker.refresh(UNREACHABLE_DB.to_owned(), 1, view(OutcomeFilter::All, ""))?;
    let (request, result) = first_result(&worker, |event| (event.request, event.result))?;
    assert_eq!(
        request, 1,
        "the worker must serve the refresh it was queued"
    );
    let Err(error) = result else {
        return Err("an unreachable database must be reported as an error".into());
    };
    assert!(
        error.starts_with("could not open PostgreSQL inventory · "),
        "{error}"
    );
    Ok(())
}

fn accept_worker(listener: &std::net::TcpListener) -> TestResult<std::net::TcpStream> {
    listener.set_nonblocking(true)?;
    let interval = Duration::from_millis(5);
    let timeout = Duration::from_secs(5);
    let deadline = std::time::Instant::now() + timeout;
    for _ in 0..poll_budget(timeout, interval) {
        match listener.accept() {
            Ok((stream, _peer)) => return Ok(stream),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(error.into()),
        }
        if std::time::Instant::now() >= deadline {
            return Err("the worker did not connect within 5 seconds".into());
        }
        std::thread::sleep(interval);
    }
    Err("the worker did not connect within 5 seconds".into())
}

#[test]
fn given_a_worker_mid_refresh_when_two_more_refreshes_arrive_then_the_third_is_refused()
-> TestResult {
    let worker = OperationsWorker::start(SignalToUI::default())?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let target = format!("postgres://nobody@{}/absent", listener.local_addr()?);

    worker.refresh(target.clone(), 1, view(OutcomeFilter::All, ""))?;
    let held_socket = accept_worker(&listener)?;
    worker.refresh(target.clone(), 2, view(OutcomeFilter::All, ""))?;
    let Err(error) = worker.refresh(target, 3, view(OutcomeFilter::All, "")) else {
        return Err("a third refresh must be refused while one is queued".into());
    };
    assert!(
        matches!(error, TrySendError::Full(_)),
        "a full queue must refuse the refresh: {error:?}"
    );
    drop(held_socket);
    Ok(())
}

#[test]
fn given_a_worker_mid_refresh_when_the_panel_goes_away_then_drop_is_prompt() -> TestResult {
    let worker = OperationsWorker::start(SignalToUI::default())?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let target = format!("postgres://nobody@{}/absent", listener.local_addr()?);
    worker.refresh(target.clone(), 1, view(OutcomeFilter::All, ""))?;
    let held_socket = accept_worker(&listener)?;

    worker.refresh(target, 2, view(OutcomeFilter::All, ""))?;

    let started = std::time::Instant::now();
    drop(worker);
    let elapsed = started.elapsed();
    drop(held_socket);

    assert!(
        elapsed < Duration::from_secs(5),
        "dropping a mid-refresh worker must not wait out the report timeout: {elapsed:?}"
    );
    Ok(())
}

#[test]
fn a_worker_whose_thread_never_started_reports_that_it_stopped() {
    let (commands, receiver) = mpsc::sync_channel(1);
    drop(receiver);
    let worker = OperationsWorker {
        commands,
        results: None,
        thread: None,
        cancel: Arc::new(Notify::new()),
        cancelled: Arc::new(AtomicBool::new(false)),
    };
    assert!(matches!(
        worker.refresh("sweep-1".to_owned(), 1, view(OutcomeFilter::All, "")),
        Err(TrySendError::Disconnected(_))
    ));
    assert!(worker.is_finished());
}

#[test]
fn given_a_stack_size_the_system_allows_when_starting_then_the_worker_serves_and_stops()
-> Result<(), Box<dyn std::error::Error>> {
    let worker = OperationsWorker::start_with_stack(SignalToUI::default(), 1 << 20)?;
    assert!(!worker.is_finished());
    let Ok(None) = worker.try_result() else {
        return Err("a started worker must have an empty, open result queue".into());
    };
    Ok(())
}
