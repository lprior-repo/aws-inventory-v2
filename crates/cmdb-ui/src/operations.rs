use cmdb_ui::freshness::FreshnessPanel;
use cmdb_ui::naming::grouped;
use cmdb_view::{Database, ScopeOutcome};
use inventory_read::model::{
    DatabaseCounts, LodSummary, ScopeFreshnessQuery, ScopeOutcomeCounts, ScopeOutcomeSelection,
};
use makepad_widgets::makepad_platform::thread::SignalToUI;
use makepad_widgets::*;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::runtime::Builder;

const SCOPE_LIMIT: usize = 250;
const REPORT_TIMEOUT: Duration = Duration::from_secs(20);
const OUTCOME_CARDS: [(OutcomeFilter, &[LiveId]); 6] = [
    (OutcomeFilter::Complete, ids!(outcome_complete)),
    (OutcomeFilter::Partial, ids!(outcome_partial)),
    (OutcomeFilter::Inaccessible, ids!(outcome_inaccessible)),
    (OutcomeFilter::Unsupported, ids!(outcome_unsupported)),
    (OutcomeFilter::Failed, ids!(outcome_failed)),
    (OutcomeFilter::Unobserved, ids!(outcome_unobserved)),
];
/// The count label laid over each card in `OUTCOME_CARDS`, in the same order.
const OUTCOME_COUNTS: [&[LiveId]; 6] = [
    ids!(outcome_complete_count),
    ids!(outcome_partial_count),
    ids!(outcome_inaccessible_count),
    ids!(outcome_unsupported_count),
    ids!(outcome_failed_count),
    ids!(outcome_unobserved_count),
];
const QUEUE_TOGGLES: [(OutcomeFilter, &[LiveId]); 2] = [
    (OutcomeFilter::All, ids!(ops_outcome_all)),
    (OutcomeFilter::FailedOrPartial, ids!(ops_outcome_failures)),
];

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // Unselected face; `style_choice` swaps in the selected face. Focus keeps
    // the resting face so a clicked card never falls back to the theme's grey
    // focus fill.
    mod.widgets.OperationsMetric = ButtonFlatter{
        width: Fill height: Fill
        align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 14 right: 8 top: 0 bottom: 0}
        text: ""
        draw_bg +: {
            color: #102735
            color_hover: #153342
            color_down: #19404b
            color_focus: #102735
            border_color: #25414d
            border_color_hover: #3e777b
            border_color_down: #55d9cb
            border_color_focus: #25414d
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: #c9d8dc
            color_hover: #ffffff
            color_down: #ffffff
            color_focus: #c9d8dc
            text_style: theme.font_body_s
        }
    }

    mod.widgets.OperationsToggle = mod.widgets.OperationsMetric{
        width: Fit height: 32
        align: Align{x: 0.5 y: 0.5}
        padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
    }

    // An outcome tile: the whole card is the (text-less) filter button, with
    // its count over a muted caption laid on top.
    let OperationsTile = View{width: Fill height: 56 flow: Overlay}
    let OperationsTileFace = View{
        width: Fill height: Fill
        flow: Down spacing: 1
        align: Align{y: 0.5}
        padding: Inset{left: 14 right: 8 top: 0 bottom: 0}
    }
    let OperationsTileCount = Label{
        width: Fill height: Fit text: "0"
        draw_text.color: #f0f7f7
        draw_text.text_style: theme.font_title_s
    }
    let OperationsTileCaption = Label{
        width: Fill height: Fit
        draw_text.color: #8fa6b0
        draw_text.text_style: theme.font_body_s
    }

    let OperationsScopeRow = View{
        width: Fill height: 72
        flow: Down spacing: 0
        scope_card := RoundedView{
            width: Fill height: 71
            flow: Right spacing: 12
            align: Align{y: 0.5}
            padding: Inset{left: 13 right: 12 top: 7 bottom: 7}
            draw_bg.color: #0e2330
            draw_bg.border_color: #1e3947
            draw_bg.border_radius: theme.radius_s
            View{
                width: Fill height: Fit
                flow: Down spacing: 5
                scope_title := Label{
                    width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                    text: ""
                    draw_text.color: #e4eff0
                    draw_text.text_style: theme.font_body_s
                }
                scope_meta := Label{
                    width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                    text: ""
                    draw_text.color: #829ba5
                    draw_text.text_style: theme.font_code
                }
            }
            View{
                width: 108 height: Fit
                flow: Down spacing: 4
                outcome_label := Label{
                    width: Fill height: Fit max_lines: 1
                    text: ""
                    draw_text.color: #e6c48f
                    draw_text.text_style: theme.font_body_s
                }
                age_label := Label{
                    width: Fill height: Fit max_lines: 1
                    text: ""
                    draw_text.color: #b6c6cb
                    draw_text.text_style: theme.font_body_s
                }
            }
            open_scope := ButtonFlatter{
                width: 94 height: 28
                text: "Open region"
                align: Align{x: 0.5 y: 0.5}
                padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                draw_bg +: {
                    color: #122e3c
                    color_hover: #1b4352
                    color_down: #245d69
                    border_color: #274957
                    border_color_hover: #42d6c4
                    border_color_down: #55d9cb
                    border_radius: theme.radius_s
                }
                draw_text +: {
                    color: #c2d5d9
                    color_hover: #f3fbfa
                    color_down: #ffffff
                    text_style: theme.font_body_s
                }
            }
        }
    }

    let OperationsEmpty = View{
        width: Fill height: 112
        align: Center
        empty_message := Label{
            width: Fill height: Fit
            text: "Loading API checks…"
            align: Align{x: 0.5 y: 0.5}
            draw_text.color: #91a8b1
            draw_text.text_style: theme.font_body_s
        }
    }

    mod.widgets.OperationsPanelBase = #(OperationsPanel::register_widget(vm))
    mod.widgets.OperationsPanel = set_type_default() do mod.widgets.OperationsPanelBase{
        width: Fill height: Fill
        flow: Down spacing: 15
        padding: Inset{left: 24 right: 24 top: 22 bottom: 20}
        draw_bg.color: #091923
        View{
            width: Fill height: Fit
            flow: Right spacing: 16
            align: Align{y: 0.5}
            View{
                width: Fill height: Fit
                flow: Down spacing: 4
                collection_title := Label{
                    width: Fill height: Fit
                    text: "Collection status"
                    draw_text.color: #edf6f5
                    draw_text.text_style: theme.font_title_m
                }
                Label{
                    width: Fill height: Fit
                    text: "Saved API results, not resources or pending work. Unobserved includes regional skips."
                    draw_text.color: #8da5af
                    draw_text.text_style: theme.font_body_s
                }
            }
            refresh_ops := ButtonFlatter{
                width: 116 height: 34
                text: "Refresh"
                align: Align{x: 0.5 y: 0.5}
                padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                draw_bg +: {
                    color: #153742
                    color_hover: #1d4b55
                    color_down: #235f66
                    border_color: #32616a
                    border_color_hover: #55d9cb
                    border_color_down: #71dcdb
                    border_radius: theme.radius_s
                }
                draw_text +: {
                    color: #ddf8f2
                    color_hover: #ffffff
                    color_down: #ffffff
                    text_style: theme.font_body_s
                }
            }
        }
        View{
            width: Fill height: Fit
            flow: Right spacing: 9
            OperationsTile{
                outcome_complete := mod.widgets.OperationsMetric{}
                OperationsTileFace{outcome_complete_count := OperationsTileCount{} OperationsTileCaption{text: "Complete"}}
            }
            OperationsTile{
                outcome_partial := mod.widgets.OperationsMetric{}
                OperationsTileFace{outcome_partial_count := OperationsTileCount{} OperationsTileCaption{text: "Partial"}}
            }
            OperationsTile{
                outcome_inaccessible := mod.widgets.OperationsMetric{}
                OperationsTileFace{outcome_inaccessible_count := OperationsTileCount{} OperationsTileCaption{text: "Inaccessible"}}
            }
            OperationsTile{
                outcome_unsupported := mod.widgets.OperationsMetric{}
                OperationsTileFace{outcome_unsupported_count := OperationsTileCount{} OperationsTileCaption{text: "Unsupported"}}
            }
            OperationsTile{
                outcome_failed := mod.widgets.OperationsMetric{}
                OperationsTileFace{outcome_failed_count := OperationsTileCount{} OperationsTileCaption{text: "Failed"}}
            }
            OperationsTile{
                outcome_unobserved := mod.widgets.OperationsMetric{}
                OperationsTileFace{outcome_unobserved_count := OperationsTileCount{} OperationsTileCaption{text: "Unobserved"}}
            }
        }
        View{
            width: Fill height: Fill
            flow: Right spacing: 15
            RoundedView{
                width: Fill height: Fill
                flow: Down spacing: 12
                padding: Inset{left: 15 right: 15 top: 14 bottom: 12}
                draw_bg.color: #0b1d29
                draw_bg.border_color: #1b3644
                draw_bg.border_radius: theme.radius_s
                View{
                    width: Fill height: Fit
                    flow: Down spacing: 3
                    Label{
                        width: Fill height: Fit
                        text: "API checks"
                        draw_text.color: #e2eded
                        draw_text.text_style: theme.font_title_s
                    }
                    ops_status := Label{
                        width: Fill height: Fit
                        text: "Loading API checks…"
                        draw_text.color: #849ca6
                        draw_text.text_style: theme.font_body_s
                    }
                }
                View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    align: Align{y: 0.5}
                    ops_search := TextInput{
                        width: Fill height: 34
                        empty_text: "Search account, region, service, operation, or sweep"
                        padding: Inset{left: 10 right: 8 top: 6 bottom: 0}
                        draw_bg +: {
                            color: #0d2431
                            color_hover: #122e3d
                            color_focus: #0b1d2b
                            color_empty: #0d2431
                            border_color: #203d4c
                            border_color_hover: #2d5663
                            border_color_focus: #55d9cb
                            border_color_empty: #203d4c
                            border_radius: theme.radius_s
                        }
                        draw_text +: {
                            color: #d2e0e3
                            color_empty: #849aa3
                            text_style: theme.font_body_s
                        }
                    }
                    ops_outcome_all := mod.widgets.OperationsToggle{text: "All checks"}
                    ops_outcome_failures := mod.widgets.OperationsToggle{text: "Failed or partial"}
                }
                View{
                    width: Fill height: 23
                    flow: Right spacing: 12
                    Label{width: Fill height: Fit text: "API CHECK / SWEEP" draw_text.color: #78919a draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    Label{width: 108 height: Fit text: "OUTCOME / AGE" draw_text.color: #78919a draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    Label{width: 78 height: Fit text: ""}
                }
                queue := PortalList{
                    width: Fill height: Fill
                    spacing: 6
                    scroll_bar: ScrollBar{}
                    ScopeRow := CachedView{OperationsScopeRow{}}
                    Empty := CachedView{OperationsEmpty{}}
                }
            }
            RoundedView{
                width: 290 height: Fill
                flow: Down spacing: 14
                padding: Inset{left: 16 right: 16 top: 15 bottom: 14}
                draw_bg.color: #0d202d
                draw_bg.border_color: #1d3947
                draw_bg.border_radius: theme.radius_s
                Label{
                    width: Fill height: Fit text: "STORED RECORDS"
                    draw_text.color: #83a0aa
                    draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                }
                View{width: Fill height: Fit flow: Right
                    Label{width: Fill height: Fit text: "All records" draw_text.color: #a0b5bc draw_text.text_style: theme.font_body_s}
                    ops_resources := Label{width: Fit height: Fit text: "—" draw_text.color: #eff6f5 draw_text.text_style: theme.font_bold}
                }
                View{width: Fill height: Fit flow: Right
                    Label{width: Fill height: Fit text: "Accounts / regions" draw_text.color: #a0b5bc draw_text.text_style: theme.font_body_s}
                    ops_accounts_regions := Label{width: Fit height: Fit text: "— / —" draw_text.color: #eff6f5 draw_text.text_style: theme.font_bold}
                }
                SolidView{width: Fill height: 1 draw_bg.color: #203a47}
                Label{
                    width: Fill height: Fit text: "RELATIONSHIP MODEL"
                    draw_text.color: #83a0aa
                    draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                }
                View{width: Fill height: Fit flow: Right
                    Label{width: Fill height: Fit text: "Relationships" draw_text.color: #a0b5bc draw_text.text_style: theme.font_body_s}
                    ops_edges := Label{width: Fit height: Fit text: "—" draw_text.color: #eff6f5 draw_text.text_style: theme.font_bold}
                }
                View{width: Fill height: Fit flow: Right
                    Label{width: Fill height: Fit text: "Records with relationships" draw_text.color: #a0b5bc draw_text.text_style: theme.font_body_s}
                    ops_connected := Label{width: Fit height: Fit text: "—" draw_text.color: #eff6f5 draw_text.text_style: theme.font_bold}
                }
                View{width: Fill height: Fit flow: Right
                    Label{width: Fill height: Fit text: "Records without" draw_text.color: #a0b5bc draw_text.text_style: theme.font_body_s}
                    ops_isolated := Label{width: Fit height: Fit text: "—" draw_text.color: #eff6f5 draw_text.text_style: theme.font_bold}
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutcomeFilter {
    All,
    #[default]
    FailedOrPartial,
    Complete,
    Partial,
    Inaccessible,
    Unsupported,
    Failed,
    Unobserved,
}

/// The queue the operator asked for: an outcome filter plus a search needle.
/// Both run in PostgreSQL against every stored scope before the page is cut.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueueView {
    pub filter: OutcomeFilter,
    pub search: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationsAction {
    OpenScope {
        account: String,
        region: String,
        service: String,
        operation: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ScopeClick {
    epoch: u64,
    action: OperationsAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationsReport {
    pub freshness: FreshnessPanel,
    pub counts: DatabaseCounts,
    pub lod: LodSummary,
    /// The queue view these rows were loaded for.
    pub view: QueueView,
}

#[derive(Default)]
enum OperationsState {
    #[default]
    Unconfigured,
    Loading,
    Ready,
    Error(String),
}

enum Command {
    Refresh {
        target: String,
        request: u64,
        view: QueueView,
    },
    Stop,
}

struct ResultEvent {
    request: u64,
    result: Result<OperationsReport, String>,
}

struct OperationsWorker {
    commands: SyncSender<Command>,
    results: Option<Receiver<ResultEvent>>,
    thread: Option<JoinHandle<()>>,
}

const OPERATIONS_WORKER_STACK: usize = 2 * 1024 * 1024;

/// Serve operations refreshes until asked to stop or the panel goes away.
fn serve(receiver: Receiver<Command>, events: SyncSender<ResultEvent>, signal: SignalToUI) {
    let runtime = Builder::new_current_thread().enable_all().build();
    while let Ok(command) = receiver.recv() {
        let Command::Refresh {
            target,
            request,
            view,
        } = command
        else {
            break;
        };
        let result = match &runtime {
            Ok(runtime) => runtime
                .block_on(async {
                    tokio::time::timeout(REPORT_TIMEOUT, load_report(&target, view)).await
                })
                .map_err(|_| "Operations report timed out after 20 seconds".to_owned())
                .and_then(|result| result),
            Err(error) => {
                tracing::error!(error = %error, "operations worker runtime unavailable");
                Err("Operations worker runtime unavailable".to_owned())
            }
        };
        if events.send(ResultEvent { request, result }).is_err() {
            break;
        }
        signal.set();
    }
}

impl OperationsWorker {
    fn start(signal: SignalToUI) -> Result<Self, String> {
        Self::start_with_stack(signal, OPERATIONS_WORKER_STACK)
    }

    /// Starts the worker thread. A thread the operating system refuses to start
    /// must not panic the UI thread, so the refusal is returned with its reason.
    fn start_with_stack(signal: SignalToUI, stack: usize) -> Result<Self, String> {
        let (commands, receiver) = mpsc::sync_channel(1);
        let (events, results) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("cmdb-operations-worker".to_owned())
            .stack_size(stack)
            .spawn(move || serve(receiver, events, signal))
            .map_err(|error| format!("Operations worker could not start · {error}"))?;
        Ok(Self {
            commands,
            results: Some(results),
            thread: Some(thread),
        })
    }

    fn refresh(
        &self,
        target: String,
        request: u64,
        view: QueueView,
    ) -> Result<(), TrySendError<Command>> {
        self.commands.try_send(Command::Refresh {
            target,
            request,
            view,
        })
    }

    fn try_result(&self) -> Result<Option<ResultEvent>, ()> {
        match self.results.as_ref().ok_or(())?.try_recv() {
            Ok(event) => Ok(Some(event)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }

    fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for OperationsWorker {
    fn drop(&mut self) {
        drop(self.results.take());
        drop(self.commands.try_send(Command::Stop));
        if let Some(worker) = self.thread.take()
            && worker.join().is_err()
        {
            tracing::error!("operations worker panicked");
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct OperationsPanel {
    #[deref]
    view: View,
    #[rust]
    database_target: Option<String>,
    #[rust]
    worker: Option<OperationsWorker>,
    #[rust]
    report: Option<OperationsReport>,
    #[rust]
    state: OperationsState,
    #[rust]
    active: bool,
    #[rust]
    loaded: bool,
    #[rust]
    loading: bool,
    #[rust]
    next_request: u64,
    #[rust]
    in_flight: Option<u64>,
    #[rust]
    refresh_after_current: bool,
    #[rust]
    refresh_deferred: bool,
    #[rust]
    queue_view: QueueView,
    #[rust]
    click_epoch: u64,
}

impl OperationsPanel {
    /// Starts this panel's worker with `stack`. The panel must hold no worker:
    /// assigning one would drop it, which joins its thread. Returns the
    /// refusal when the operating system will not start the thread.
    #[cfg(test)]
    fn start_worker_for_test(&mut self, stack: usize) -> Result<(), String> {
        self.worker = Some(OperationsWorker::start_with_stack(
            SignalToUI::default(),
            stack,
        )?);
        Ok(())
    }

    /// Ends the held worker's thread the way a stopped worker ends: its command
    /// channel closes, `serve` returns and the result channel disconnects.
    /// The sender put in its place has no receiver, so a later refresh through
    /// the held worker is refused. The panel keeps holding the worker.
    /// Returns whether there was one to stop.
    #[cfg(test)]
    fn stop_worker_thread_for_test(&mut self) -> bool {
        let Some(worker) = self.worker.as_mut() else {
            return false;
        };
        drop(std::mem::replace(
            &mut worker.commands,
            mpsc::sync_channel::<Command>(1).0,
        ));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !worker.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        worker.is_finished()
    }

    /// Ends the held worker's thread as `stop_worker_thread_for_test` does and
    /// discards any result it left unread, so the panel sees a worker that
    /// stopped without answering the load it was given. Returns whether there
    /// was one to stop.
    #[cfg(test)]
    fn lose_worker_thread_for_test(&mut self) -> bool {
        if !self.stop_worker_thread_for_test() {
            return false;
        }
        let _ = self.worker.as_ref().map(OperationsWorker::try_result);
        true
    }

    pub fn set_database(&mut self, cx: &mut Cx, target: Option<&str>) {
        if self.database_target.as_deref() == target {
            return;
        }
        self.database_target = target.map(str::to_owned);
        self.click_epoch = self.click_epoch.saturating_add(1);
        self.report = None;
        self.in_flight = None;
        self.refresh_after_current = false;
        self.refresh_deferred = false;
        self.loaded = false;
        self.loading = false;
        self.state = if target.is_some() {
            OperationsState::Unconfigured
        } else {
            OperationsState::Error("Database URL is not configured".to_owned())
        };
        if self.active {
            self.refresh(cx);
        }
        self.sync(cx);
    }

    pub fn activate(&mut self, cx: &mut Cx) {
        self.active = true;
        if !self.loaded && !self.loading && !self.refresh_deferred {
            self.refresh(cx);
        }
    }

    /// Reload counts and the queue for the current view. While a load runs the
    /// request is coalesced: the running result is discarded and one fresh load
    /// starts when it lands, so a superseded view never paints over a newer one.
    pub fn refresh(&mut self, cx: &mut Cx) {
        self.refresh_deferred = false;
        let Some(target) = self.database_target.clone() else {
            self.state = OperationsState::Error("Database URL is not configured".to_owned());
            self.loading = false;
            self.loaded = true;
            self.sync(cx);
            return;
        };
        if self.loading {
            self.refresh_after_current = true;
            self.state = OperationsState::Loading;
            self.sync(cx);
            return;
        }
        let Some(request) = self.next_request.checked_add(1) else {
            self.state = OperationsState::Error("Operations request sequence exhausted".to_owned());
            self.sync(cx);
            return;
        };
        if self
            .worker
            .as_ref()
            .is_some_and(OperationsWorker::is_finished)
        {
            self.worker = None;
        }
        let worker = match self.worker.as_mut() {
            Some(worker) => worker,
            None => match OperationsWorker::start(SignalToUI::default()) {
                Ok(worker) => self.worker.insert(worker),
                Err(reason) => {
                    // The operating system refused the thread. Nothing was
                    // queued, so there is nothing to retry; report the reason.
                    self.state = OperationsState::Error(reason);
                    self.loaded = true;
                    self.sync(cx);
                    return;
                }
            },
        };
        match worker.refresh(target, request, self.queue_view.clone()) {
            Ok(()) => {
                self.next_request = request;
                self.in_flight = Some(request);
                self.loading = true;
                self.state = OperationsState::Loading;
            }
            Err(TrySendError::Full(_)) => {
                // The queued command belongs to a superseded target. Any
                // completion frees a slot; retry with the latest target/view.
                self.refresh_deferred = true;
                self.state = OperationsState::Loading;
            }
            Err(TrySendError::Disconnected(_)) => {
                self.state = OperationsState::Error("Operations worker stopped".to_owned());
                self.loaded = true;
            }
        }
        self.sync(cx);
    }

    /// Drain a completed background report. Call from the app's timer poll as
    /// well as the widget signal handler so hidden workspace panels can finish.
    pub fn poll(&mut self, cx: &mut Cx) {
        self.drain_worker(cx);
    }

    pub fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) -> Option<OperationsAction> {
        if self.view.button(cx, ids!(refresh_ops)).clicked(actions) {
            self.refresh(cx);
        }
        if let Some(search) = self.view.text_input(cx, ids!(ops_search)).changed(actions) {
            self.set_view(
                cx,
                QueueView {
                    search: search.trim().to_owned(),
                    ..self.queue_view.clone()
                },
            );
        }
        let selected = OUTCOME_CARDS
            .iter()
            .chain(QUEUE_TOGGLES.iter())
            .find(|(_, id)| self.view.button(cx, id).clicked(actions))
            .map(|(filter, _)| *filter);
        if let Some(filter) = selected {
            self.set_view(
                cx,
                QueueView {
                    filter,
                    ..self.queue_view.clone()
                },
            );
        }
        let queue = self.view.portal_list(cx, ids!(queue));
        queue
            .items_with_actions(actions)
            .into_iter()
            .find_map(|(item_id, item)| {
                queue.drawn_slot(item_id)?;
                let button = item.widget(cx, ids!(open_scope));
                let click = actions.find_widget_action(button.widget_uid())?;
                if !matches!(click.cast(), ButtonAction::Clicked(_)) {
                    return None;
                }
                let captured = click
                    .data
                    .as_ref()?
                    .downcast_ref::<Option<ScopeClick>>()?
                    .as_ref()?;
                let current = button.action_data()?;
                // Reject a held press if its row was replaced or the queue context changed.
                if self.click_epoch == u64::MAX
                    || captured.epoch != self.click_epoch
                    || current.downcast_ref::<Option<ScopeClick>>()?.as_ref() != Some(captured)
                {
                    return None;
                }
                Some(captured.action.clone())
            })
    }

    fn set_view(&mut self, cx: &mut Cx, view: QueueView) {
        if self.queue_view == view {
            return;
        }
        self.queue_view = view;
        self.click_epoch = self.click_epoch.saturating_add(1);
        self.refresh(cx);
    }

    fn drain_worker(&mut self, cx: &mut Cx) {
        loop {
            let event = match self.worker.as_ref().map(OperationsWorker::try_result) {
                None | Some(Ok(None)) => return,
                Some(Ok(Some(event))) => event,
                Some(Err(())) => {
                    self.worker = None;
                    self.in_flight = None;
                    self.loading = false;
                    if self.refresh_deferred {
                        self.refresh(cx);
                        return;
                    }
                    self.loaded = true;
                    self.state = OperationsState::Error("Operations worker stopped".to_owned());
                    self.sync(cx);
                    // A refresh coalesced behind the load that died was never
                    // served. Start it on a fresh worker instead of dropping it.
                    if std::mem::take(&mut self.refresh_after_current) {
                        self.refresh(cx);
                    }
                    return;
                }
            };
            if self.refresh_deferred {
                self.refresh(cx);
            } else {
                self.apply_result(cx, event);
            }
        }
    }

    fn apply_result(&mut self, cx: &mut Cx, event: ResultEvent) {
        if self.in_flight != Some(event.request) {
            return;
        }
        self.in_flight = None;
        self.loading = false;
        self.loaded = true;
        if self.refresh_after_current {
            self.refresh_after_current = false;
            self.refresh(cx);
            return;
        }
        match event.result {
            Ok(report) => {
                self.report = Some(report);
                self.state = OperationsState::Ready;
            }
            Err(error) => self.state = OperationsState::Error(error),
        }
        self.sync(cx);
    }

    fn status_text(&self) -> String {
        match &self.state {
            OperationsState::Unconfigured => "Waiting for PostgreSQL coverage data".to_owned(),
            OperationsState::Loading => "Loading API checks…".to_owned(),
            OperationsState::Error(error) => format!("Operations data unavailable · {error}"),
            OperationsState::Ready => self
                .report
                .as_ref()
                .map_or_else(|| "No operations report available".to_owned(), queue_status),
        }
    }

    fn empty_text(&self) -> String {
        match (&self.state, &self.report) {
            (OperationsState::Ready, Some(report)) => empty_queue(report),
            _ => self.status_text(),
        }
    }

    fn sync(&mut self, cx: &mut Cx) {
        self.view
            .label(cx, ids!(ops_status))
            .set_text(cx, &self.status_text());
        let selected = self.queue_view.filter;
        let counts = self.report.as_ref().map(|report| report.freshness.counts);
        for ((filter, id), count_id) in OUTCOME_CARDS.into_iter().zip(OUTCOME_COUNTS) {
            let count = counts.map_or(0, |counts| outcome_count(counts, filter));
            self.view.label(cx, count_id).set_text(cx, &grouped(count));
            style_choice(cx, self.view.button(cx, id), filter == selected);
        }
        for (filter, id) in QUEUE_TOGGLES {
            style_choice(cx, self.view.button(cx, id), filter == selected);
        }
        if let Some(report) = &self.report {
            self.sync_footprint(cx, report);
        }
        self.view.redraw(cx);
    }

    fn sync_footprint(&self, cx: &mut Cx, report: &OperationsReport) {
        self.view
            .label(cx, ids!(ops_resources))
            .set_text(cx, &grouped(report.counts.resources));
        self.view.label(cx, ids!(ops_accounts_regions)).set_text(
            cx,
            &format!("{} / {}", report.counts.accounts, report.counts.regions),
        );
        self.view
            .label(cx, ids!(ops_edges))
            .set_text(cx, &grouped(report.lod.edges));
        self.view
            .label(cx, ids!(ops_connected))
            .set_text(cx, &grouped(report.lod.connected_resources));
        self.view
            .label(cx, ids!(ops_isolated))
            .set_text(cx, &grouped(report.lod.isolated_resources));
    }

    fn draw_queue(&self, cx: &mut Cx2d, list: &mut PortalList) {
        let rows = self
            .report
            .as_ref()
            .map_or(&[][..], |report| report.freshness.rows.as_slice());
        if rows.is_empty() {
            list.set_item_range(cx, 0, 1);
            // The list keeps asking for items until its viewport is full; only
            // item 0 carries the message, so it is drawn exactly once.
            while let Some(item_id) = list.next_visible_item(cx) {
                if item_id != 0 {
                    continue;
                }
                let item = list.item(cx, item_id, id!(Empty));
                item.label(cx, ids!(empty_message))
                    .set_text(cx, &self.empty_text());
                item.draw_all_unscoped(cx);
            }
            return;
        }
        let epoch = self
            .report
            .as_ref()
            .filter(|report| report.view == self.queue_view)
            .map(|_| self.click_epoch);
        list.set_item_range(cx, 0, rows.len());
        while let Some(item_id) = list.next_visible_item(cx) {
            let Some(row) = rows.get(item_id) else {
                continue;
            };
            let item = list.item(cx, item_id, id!(ScopeRow));
            item.widget(cx, ids!(open_scope))
                .set_action_data(epoch.map(|epoch| ScopeClick {
                    epoch,
                    action: OperationsAction::OpenScope {
                        account: row.account.clone(),
                        region: row.region.clone(),
                        service: row.service.clone(),
                        operation: row.operation.clone(),
                    },
                }));
            item.label(cx, ids!(scope_title)).set_text(cx, &row.scope);
            item.label(cx, ids!(scope_meta)).set_text(
                cx,
                &format!(
                    "recorded by sweep {} · last complete {}",
                    row.sweep_id, row.last_complete
                ),
            );
            item.label(cx, ids!(outcome_label))
                .set_text(cx, &sentence_case(row.outcome));
            item.label(cx, ids!(age_label))
                .set_text(cx, &format!("{} ago", row.age));
            item.draw_all_unscoped(cx);
        }
    }
}

impl Widget for OperationsPanel {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                self.draw_queue(cx, &mut list);
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        if matches!(event, Event::Signal) {
            self.drain_worker(cx);
        }
    }
}

impl OutcomeFilter {
    fn selection(self) -> ScopeOutcomeSelection {
        match self {
            Self::All => ScopeOutcomeSelection::All,
            Self::FailedOrPartial => ScopeOutcomeSelection::FailedOrPartial,
            Self::Complete => ScopeOutcomeSelection::Only(ScopeOutcome::Complete),
            Self::Partial => ScopeOutcomeSelection::Only(ScopeOutcome::Partial),
            Self::Inaccessible => ScopeOutcomeSelection::Only(ScopeOutcome::Inaccessible),
            Self::Unsupported => ScopeOutcomeSelection::Only(ScopeOutcome::Unsupported),
            Self::Failed => ScopeOutcomeSelection::Only(ScopeOutcome::Failed),
            Self::Unobserved => ScopeOutcomeSelection::Only(ScopeOutcome::Unobserved),
        }
    }

    /// The outcome qualifier as it reads before “checks”.
    fn qualifier(self) -> &'static str {
        match self {
            Self::All => "",
            Self::FailedOrPartial => "failed or partial",
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Inaccessible => "inaccessible",
            Self::Unsupported => "unsupported",
            Self::Failed => "failed",
            Self::Unobserved => "unobserved",
        }
    }
}

/// "unobserved" → "Unobserved".
fn sentence_case(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        let mut out = String::with_capacity(text.len());
        out.extend(first.to_uppercase());
        out.push_str(chars.as_str());
        out
    })
}

fn view_phrase(view: &QueueView, count: u64) -> String {
    let qualifier = view.filter.qualifier();
    let unit = if count == 1 { "check" } else { "checks" };
    let label = if qualifier.is_empty() {
        unit.to_owned()
    } else {
        format!("{qualifier} {unit}")
    };
    if view.search.is_empty() {
        label
    } else {
        format!("{label} matching “{}”", view.search)
    }
}

/// Counts this filter's matches, not all outcomes in the database.
fn queue_status(report: &OperationsReport) -> String {
    let panel = &report.freshness;
    if panel.total_scopes == 0 {
        return "No API check results saved".to_owned();
    }
    let total = grouped(panel.matching_scopes);
    let phrase = view_phrase(&report.view, panel.matching_scopes);
    if panel.truncated {
        let shown = panel.rows.len();
        format!("Showing the oldest {shown} of {total} {phrase}")
    } else {
        format!("{total} {phrase} · oldest first")
    }
}

/// The single message drawn in place of rows when a loaded view is empty.
fn empty_queue(report: &OperationsReport) -> String {
    if report.freshness.total_scopes == 0 {
        return queue_status(report);
    }
    let phrase = view_phrase(&report.view, 0);
    if report.view.search.is_empty() {
        format!("No {phrase} in saved inventory")
    } else {
        format!("No {phrase} · clear the search or pick another outcome")
    }
}

fn style_choice(cx: &mut Cx, mut button: ButtonRef, selected: bool) {
    if selected {
        script_apply_eval!(cx, button, {
            draw_bg +: {
                color: #17485a, color_hover: #1c5568, color_focus: #17485a,
                border_color: #55d9cb, border_color_hover: #7fe8dc, border_color_focus: #55d9cb
            }
            draw_text +: {color: #ffffff, color_focus: #ffffff}
        });
    } else {
        script_apply_eval!(cx, button, {
            draw_bg +: {
                color: #102735, color_hover: #153342, color_focus: #102735,
                border_color: #25414d, border_color_hover: #3e777b, border_color_focus: #25414d
            }
            draw_text +: {color: #c9d8dc, color_focus: #c9d8dc}
        });
    }
}

fn outcome_count(counts: ScopeOutcomeCounts, filter: OutcomeFilter) -> u64 {
    match filter {
        OutcomeFilter::Complete => counts.complete,
        OutcomeFilter::Partial => counts.partial,
        OutcomeFilter::Inaccessible => counts.inaccessible,
        OutcomeFilter::Unsupported => counts.unsupported,
        OutcomeFilter::Failed => counts.failed,
        OutcomeFilter::Unobserved => counts.unobserved,
        OutcomeFilter::All | OutcomeFilter::FailedOrPartial => 0,
    }
}

async fn load_report(target: &str, view: QueueView) -> Result<OperationsReport, String> {
    let database = Database::open(target)
        .await
        .map_err(|error| format!("could not open PostgreSQL inventory · {error}"))?;
    let mut snapshot = database
        .snapshot()
        .await
        .map_err(|error| format!("could not begin PostgreSQL snapshot · {error}"))?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch".to_owned())?
        .as_millis();
    let now_ms = i64::try_from(now_ms).map_err(|_| "system clock value is too large".to_owned())?;
    let query = ScopeFreshnessQuery {
        outcomes: view.filter.selection(),
        search: view.search.clone(),
    };
    let result = async {
        let counts = snapshot.counts().await.map_err(|error| error.to_string())?;
        let lod = snapshot
            .lod_summary()
            .await
            .map_err(|error| error.to_string())?;
        let report = snapshot
            .scope_freshness_matching(now_ms, SCOPE_LIMIT, &query)
            .await
            .map_err(|error| error.to_string())?;
        Ok::<_, String>(OperationsReport {
            freshness: FreshnessPanel::from_report(&report),
            counts,
            lod,
            view,
        })
    }
    .await;
    let finished = snapshot
        .finish()
        .await
        .map_err(|error| format!("could not finish PostgreSQL snapshot · {error}"));
    let report = result?;
    finished?;
    Ok(report)
}

#[cfg(test)]
#[path = "operations/tests.rs"]
mod tests;
