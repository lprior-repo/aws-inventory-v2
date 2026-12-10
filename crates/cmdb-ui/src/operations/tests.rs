use super::*;
use cmdb_ui::freshness::FreshnessRow;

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
            rows: vec![row("inaccessible"); rows],
            truncated: matching > u64::try_from(rows).unwrap_or(u64::MAX),
        },
        counts: DatabaseCounts::default(),
        lod: LodSummary::default(),
        view,
    }
}

fn view(filter: OutcomeFilter, search: &str) -> QueueView {
    QueueView {
        filter,
        search: search.to_owned(),
    }
}

#[test]
fn every_filter_maps_to_the_stored_outcome_it_names() {
    assert_eq!(OutcomeFilter::All.selection(), ScopeOutcomeSelection::All);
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
    assert_eq!(outcome_count(counts, OutcomeFilter::Complete), 1);
    assert_eq!(outcome_count(counts, OutcomeFilter::Partial), 2);
    assert_eq!(outcome_count(counts, OutcomeFilter::Inaccessible), 3);
    assert_eq!(outcome_count(counts, OutcomeFilter::Unsupported), 4);
    assert_eq!(outcome_count(counts, OutcomeFilter::Failed), 5);
    assert_eq!(outcome_count(counts, OutcomeFilter::Unobserved), 6);
    assert_eq!(outcome_count(counts, OutcomeFilter::All), 0);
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
fn worker_queue_distinguishes_full_from_disconnect() -> Result<(), &'static str> {
    let (commands, queued) = mpsc::sync_channel(1);
    let worker = OperationsWorker {
        commands,
        results: None,
        thread: None,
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
    let command = queued.try_recv().map_err(|_| "latest refresh lost")?;
    assert!(matches!(
        command,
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
    fn slot_zero_after_redraw_opens_new_displayed_identity() {
        let (a, _) = styled_row(A);
        let (b, open_b) = styled_row(B);
        let mut ui = Scene::new();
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
    fn slot_zero_before_redraw_opens_displayed_identity() {
        let (a, open_a) = styled_row(A);
        let (b, _) = styled_row(B);
        let mut ui = Scene::new();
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
        let mut ui = Scene::new();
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
        let mut ui = Scene::new();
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
        let mut ui = Scene::new();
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
        let mut ui = Scene::new();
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
    fn held_pointer_does_not_open_replacement_row() {
        let (a, _) = styled_row(A);
        let (b, open_b) = styled_row(B);
        let mut ui = Scene::new();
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
        let mut ui = Scene::new();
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
        let mut ui = Scene::new();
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
fn given_a_stack_size_the_system_refuses_when_starting_then_the_refusal_is_returned()
-> Result<(), Box<dyn std::error::Error>> {
    // 256 TiB is far past what the operating system will reserve for a thread,
    // so this is a real refusal and not a modelled one.
    let Err(error) = OperationsWorker::start_with_stack(SignalToUI::default(), 1 << 48) else {
        return Err("a refused thread must not start a worker".into());
    };
    assert!(
        error.starts_with("Operations worker could not start · "),
        "{error}"
    );
    Ok(())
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

#[test]
fn given_a_full_command_queue_when_refreshing_then_the_second_refresh_is_refused()
-> Result<(), Box<dyn std::error::Error>> {
    let worker = OperationsWorker::start(SignalToUI::default())?;
    worker.refresh("sweep-1".to_owned(), 1, view(OutcomeFilter::All, ""))?;
    let Err(TrySendError::Full(Command::Refresh { request, .. })) =
        worker.refresh("sweep-2".to_owned(), 2, view(OutcomeFilter::All, ""))
    else {
        return Err("a second refresh must be refused while the first is queued".into());
    };
    assert_eq!(request, 2);
    Ok(())
}
