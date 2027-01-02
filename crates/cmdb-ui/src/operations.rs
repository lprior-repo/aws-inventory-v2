use cmdb_ui::age::now_ms;
use cmdb_ui::freshness::{FreshnessPanel, FreshnessRow};
use cmdb_ui::naming::grouped;
use cmdb_view::{Database, ScanProgress, ScopeOutcome};
use inventory_read::model::{
    DatabaseCounts, LodSummary, ScopeFreshnessQuery, ScopeOutcomeCounts, ScopeOutcomeSelection,
};
use makepad_widgets::makepad_platform::thread::SignalToUI;
use makepad_widgets::{
    ActionTrait, Actions, Apply, Area, ButtonAction, ButtonRef, ButtonWidgetExt, Cx, Cx2d, DVec2,
    DrawStep, DrawStepApi, Event, LabelRef, LabelWidgetExt, LabelWidgetRefExt, LiveId, NextFrame,
    PortalList, PortalListWidgetExt, PortalListWidgetRefExt, Scope, Script, ScriptApply,
    ScriptDeriveMarker, ScriptHook, ScriptMod, ScriptNew, ScriptObject, ScriptTypeId,
    ScriptTypeProps, ScriptValue, ScriptVm, ScriptVmCx, TextInputWidgetExt, Timer, Vec2d, View,
    ViewRef, ViewWidgetExt, ViewWidgetRefExt, Walk, Widget, WidgetActionsApi, WidgetNode,
    WidgetRef, WidgetRegister, WidgetUid, dvec2, id, ids, live_id, register_widget,
    script_apply_eval, script_proto_build_c, script_proto_inner, script_type_check_c,
};
#[cfg(test)]
use makepad_widgets::{
    ButtonWidgetRefExt, DrawEvent, DrawList2d, DrawListExt, DrawPass, KeyCode, KeyEvent,
    KeyFocusEvent, KeyModifiers, Layout, MouseButton, MouseDownEvent, MouseUpEvent, TimerEvent,
    WindowId, script_eval,
};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::runtime::Builder;
use tokio::sync::Notify;

const SCOPE_LIMIT: usize = 250;

const STALE_AGE_MS: i64 = 7 * 24 * 60 * 60 * 1_000;
const REPORT_TIMEOUT: Duration = Duration::from_secs(20);

const NO_FIGURE: &str = "—";
const OUTCOME_CARDS: [(OutcomeFilter, &[LiveId]); 6] = [
    (OutcomeFilter::Complete, ids!(outcome_complete)),
    (OutcomeFilter::Partial, ids!(outcome_partial)),
    (OutcomeFilter::Inaccessible, ids!(outcome_inaccessible)),
    (OutcomeFilter::Unsupported, ids!(outcome_unsupported)),
    (OutcomeFilter::Failed, ids!(outcome_failed)),
    (OutcomeFilter::Unobserved, ids!(outcome_unobserved)),
];

const OUTCOME_COUNTS: [&[LiveId]; 6] = [
    ids!(outcome_complete_count),
    ids!(outcome_partial_count),
    ids!(outcome_inaccessible_count),
    ids!(outcome_unsupported_count),
    ids!(outcome_failed_count),
    ids!(outcome_unobserved_count),
];
const QUEUE_TOGGLES: [(OutcomeFilter, &[LiveId]); 4] = [
    (OutcomeFilter::Excluded, ids!(ops_outcome_excluded)),
    (OutcomeFilter::DnsFailure, ids!(ops_outcome_dns)),
    (OutcomeFilter::All, ids!(ops_outcome_all)),
    (OutcomeFilter::FailedOrPartial, ids!(ops_outcome_failures)),
];

mod ring;
mod ui;
use ring::{OutcomeRing, Reveal, compact_count, frame_needed, ring_fractions};
pub use ui::script_mod;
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
    Excluded,
    DnsFailure,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueueView {
    pub filter: OutcomeFilter,
    pub search: String,
    pub stale_only: bool,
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

struct FootprintText {
    resources: String,
    accounts_regions: String,
    edges: String,
    connected: String,
    isolated: String,
}

impl FootprintText {
    fn new(
        deployed: Option<DeployedFootprint>,
        report: Option<&OperationsReport>,
        deployed_mode: bool,
    ) -> Self {
        if deployed_mode {
            return Self::deployed(deployed);
        }
        Self::stored(report)
    }

    fn deployed(deployed: Option<DeployedFootprint>) -> Self {
        let number = |value: fn(DeployedFootprint) -> Option<u64>| {
            deployed
                .and_then(value)
                .map_or_else(|| NO_FIGURE.to_owned(), grouped)
        };
        Self {
            resources: number(|value| value.resources),
            accounts_regions: format!(
                "{} / {}",
                number(|value| value.accounts),
                number(|value| value.regions)
            ),
            edges: number(|value| value.relationships),
            connected: number(|value| value.connected),
            isolated: number(|value| value.isolated),
        }
    }

    fn stored(report: Option<&OperationsReport>) -> Self {
        let number = |value: fn(&OperationsReport) -> u64| {
            report.map_or_else(|| NO_FIGURE.to_owned(), |report| grouped(value(report)))
        };
        Self {
            resources: number(|report| report.counts.resources),
            accounts_regions: report.map_or_else(
                || format!("{NO_FIGURE} / {NO_FIGURE}"),
                |report| format!("{} / {}", report.counts.accounts, report.counts.regions),
            ),
            edges: number(|report| report.lod.edges),
            connected: number(|report| report.lod.connected_resources),
            isolated: number(|report| report.lod.isolated_resources),
        }
    }

    fn title(deployed: Option<DeployedFootprint>, deployed_mode: bool) -> &'static str {
        if !deployed_mode {
            "STORED RECORDS"
        } else if deployed.is_some_and(|footprint| footprint.partial) {
            "PARTIAL DEPLOYED ESTATE"
        } else {
            "DEPLOYED ESTATE"
        }
    }
}

struct QueueRow<'a> {
    id: usize,
    row: &'a FreshnessRow,
    existed: bool,
    epoch: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationsReport {
    pub freshness: FreshnessPanel,
    pub counts: DatabaseCounts,
    pub lod: LodSummary,
    pub scan: Option<ScanProgress>,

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

    cancel: Arc<Notify>,

    cancelled: Arc<AtomicBool>,
}

fn serve(
    receiver: Receiver<Command>,
    events: SyncSender<ResultEvent>,
    signal: SignalToUI,
    cancel: Arc<Notify>,
    cancelled: Arc<AtomicBool>,
) {
    let runtime = Builder::new_current_thread().enable_all().build();
    while let Ok(command) = receiver.recv() {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let Command::Refresh {
            target,
            request,
            view,
        } = command
        else {
            break;
        };
        let result = match &runtime {
            Ok(resolved_runtime) => resolved_runtime.block_on(async {
                tokio::select! {
                    timed = tokio::time::timeout(REPORT_TIMEOUT, load_report(&target, view)) => {
                        match timed {
                            Ok(report) => report,
                            Err(_) => Err("Operations report timed out after 20 seconds".to_owned()),
                        }
                    }
                    _ = cancel.notified() => Err("Operations refresh cancelled".to_owned()),
                }
            }),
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
        Self::spawn(
            thread::Builder::new().name("cmdb-operations-worker".to_owned()),
            signal,
        )
    }

    #[cfg(test)]
    fn start_with_stack(signal: SignalToUI, stack: usize) -> Result<Self, String> {
        let builder = thread::Builder::new()
            .name("cmdb-operations-worker".to_owned())
            .stack_size(stack);
        Self::spawn(builder, signal)
    }

    fn spawn(builder: thread::Builder, signal: SignalToUI) -> Result<Self, String> {
        let (commands, receiver) = mpsc::sync_channel(1);
        let (events, results) = mpsc::sync_channel(1);
        let cancel = Arc::new(Notify::new());
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_for_thread = Arc::clone(&cancel);
        let cancelled_for_thread = Arc::clone(&cancelled);
        let thread = builder
            .spawn(move || {
                serve(
                    receiver,
                    events,
                    signal,
                    cancel_for_thread,
                    cancelled_for_thread,
                )
            })
            .map_err(|error| format!("Operations worker could not start · {error}"))?;
        Ok(Self {
            commands,
            results: Some(results),
            thread: Some(thread),
            cancel,
            cancelled,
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
        self.cancelled.store(true, Ordering::Relaxed);
        self.cancel.notify_one();
        drop(self.results.take());
        drop(self.commands.try_send(Command::Stop));
        if let Some(worker) = self.thread.take()
            && worker.join().is_err()
        {
            tracing::error!("operations worker panicked");
        }
    }
}

pub const SCAN_POLL_SECONDS: f64 = 10.0;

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
    deployed_footprint: Option<DeployedFootprint>,

    #[rust]
    painted_outcome: Vec<Option<&'static str>>,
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
    technical: bool,
    #[rust]
    click_epoch: u64,

    #[rust]
    displayed: Option<[u64; 6]>,

    #[rust]
    reveal: Option<Reveal>,
    #[rust]
    reduced_motion: bool,
    #[rust]
    next_frame: NextFrame,
    #[rust]
    scan_status: crate::scan_status::ScanStatusPanel,
    #[rust]
    scan_timer: Timer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DeployedFootprint {
    resources: Option<u64>,
    accounts: Option<u64>,
    regions: Option<u64>,
    relationships: Option<u64>,
    connected: Option<u64>,
    isolated: Option<u64>,
    partial: bool,
}

fn deployed_footprint(estate: &crate::data::Estate, errored: bool) -> DeployedFootprint {
    let node_keys = estate
        .nodes
        .iter()
        .map(|row| row.key.as_str())
        .collect::<HashSet<_>>();
    let accounts = estate
        .nodes
        .iter()
        .map(|row| row.account.as_str())
        .collect::<HashSet<_>>();
    let regions = estate
        .nodes
        .iter()
        .map(|row| row.region.as_str())
        .collect::<HashSet<_>>();
    let mut connected = HashSet::new();
    for edge in &estate.edges {
        if node_keys.contains(edge.from.as_str()) {
            connected.insert(edge.from.as_str());
        }
        if node_keys.contains(edge.to.as_str()) {
            connected.insert(edge.to.as_str());
        }
    }
    let resources = u64::try_from(estate.nodes.len()).unwrap_or(u64::MAX);
    let converted_connected = u64::try_from(connected.len()).unwrap_or(u64::MAX);
    let nodes_available = !errored || !estate.nodes.is_empty();
    let relationships_available = !errored && !estate.edges_truncated;
    DeployedFootprint {
        resources: nodes_available.then_some(resources),
        accounts: nodes_available.then(|| u64::try_from(accounts.len()).unwrap_or(u64::MAX)),
        regions: nodes_available.then(|| u64::try_from(regions.len()).unwrap_or(u64::MAX)),
        relationships: relationships_available
            .then(|| u64::try_from(estate.edges.len()).unwrap_or(u64::MAX)),
        connected: relationships_available.then_some(converted_connected),
        isolated: relationships_available.then_some(resources.saturating_sub(converted_connected)),
        partial: errored || estate.edges_truncated,
    }
}

#[cfg(test)]
const WORKER_STOP_POLLS: usize = 400;

impl OperationsPanel {
    #[cfg(test)]
    fn start_worker_for_test(&mut self, stack: usize) -> Result<(), String> {
        self.worker = Some(OperationsWorker::start_with_stack(
            SignalToUI::default(),
            stack,
        )?);
        Ok(())
    }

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
        for _ in 0..WORKER_STOP_POLLS {
            if worker.is_finished() || std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        worker.is_finished()
    }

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
        self.deployed_footprint = None;
        self.displayed = None;
        self.reveal = None;
        self.next_frame = NextFrame::default();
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
        self.set_technical(cx, false);
        self.view
            .view(cx, ids!(ops_summary))
            .set_scroll_pos(cx, dvec2(0., 0.));
        if !self.loaded && !self.loading && !self.refresh_deferred {
            self.refresh(cx);
        }
    }

    pub fn set_deployed(&mut self, cx: &mut Cx, estate: &crate::data::Estate, errored: bool) {
        self.deployed_footprint = Some(deployed_footprint(estate, errored));
        if self.technical {
            self.sync_footprint(cx, self.report.as_ref());
        }
    }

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

    #[must_use]
    pub const fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn set_reduced_motion(&mut self, cx: &mut Cx, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced && self.technical {
            self.finish_reveal();
            self.paint_counts(cx);
        }
    }

    pub fn refresh_loaded_report(&mut self, cx: &mut Cx) {
        if self.loaded || self.loading {
            self.refresh(cx);
        }
    }

    pub fn poll(&mut self, cx: &mut Cx) {
        self.drain_worker(cx);
    }

    pub fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) -> Option<OperationsAction> {
        if self.view.button(cx, ids!(refresh_ops)).clicked(actions) {
            self.refresh(cx);
        }
        let switch = if self.technical {
            ids!(ops_back_to_summary)
        } else {
            ids!(ops_technical_details)
        };
        if self.view.button(cx, switch).clicked(actions) {
            self.set_technical(cx, !self.technical);
            return None;
        }
        if !self.technical {
            return None;
        }
        self.sync_queue_view(cx, actions);
        self.queue_action(cx, actions)
    }

    fn sync_queue_view(&mut self, cx: &mut Cx, actions: &Actions) {
        if let Some(search) = self.view.text_input(cx, ids!(ops_search)).changed(actions) {
            self.set_view(
                cx,
                QueueView {
                    search: search.trim().to_owned(),
                    ..self.queue_view.clone()
                },
            );
        }
        if self.view.button(cx, ids!(ops_stale)).clicked(actions) {
            self.set_view(
                cx,
                QueueView {
                    stale_only: !self.queue_view.stale_only,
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
    }

    fn queue_action(&self, cx: &mut Cx, actions: &Actions) -> Option<OperationsAction> {
        let queue = self.view.portal_list(cx, ids!(queue));
        queue
            .items_with_actions(actions)
            .into_iter()
            .find_map(|(item_id, item)| self.clicked_scope_action(cx, actions, item_id, &item))
    }

    fn clicked_scope_action(
        &self,
        cx: &mut Cx,
        actions: &Actions,
        item_id: usize,
        item: &WidgetRef,
    ) -> Option<OperationsAction> {
        let queue = self.view.portal_list(cx, ids!(queue));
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
        self.valid_scope_click(captured, current.as_ref())?;
        Some(captured.action.clone())
    }

    fn valid_scope_click(&self, captured: &ScopeClick, current: &dyn ActionTrait) -> Option<()> {
        let current = current.downcast_ref::<Option<ScopeClick>>()?.as_ref()?;
        (self.click_epoch != u64::MAX && captured.epoch == self.click_epoch && current == captured)
            .then_some(())
    }

    fn set_technical(&mut self, cx: &mut Cx, technical: bool) {
        if self.technical == technical {
            return;
        }
        self.technical = technical;
        self.click_epoch = self.click_epoch.saturating_add(1);
        cx.set_key_focus(Area::Empty);
        for id in [
            ids!(ops_summary),
            ids!(ops_summary_header),
            ids!(ops_technical_details),
        ] {
            self.view.widget(cx, id).set_visible(cx, !technical);
        }
        for id in [
            ids!(ops_details),
            ids!(ops_checks_summary),
            ids!(ops_back_to_summary),
        ] {
            self.view.widget(cx, id).set_visible(cx, technical);
        }
        if technical {
            self.start_reveal(cx);
        } else {
            self.finish_reveal();
        }
        self.sync(cx);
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
                    self.worker_stopped(cx);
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

    fn worker_stopped(&mut self, cx: &mut Cx) {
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

        if std::mem::take(&mut self.refresh_after_current) {
            self.refresh(cx);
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
                if self.technical {
                    self.start_reveal(cx);
                }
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
        self.view
            .widget(cx, ids!(refresh_busy))
            .set_visible(cx, matches!(self.state, OperationsState::Loading));
        if self.technical {
            self.sync_details(cx);
        } else {
            self.sync_summary(cx);
        }
        self.sync_scan(cx);
        self.update_scan_timer(cx);
        self.view.redraw(cx);
    }

    fn scan_running(&self) -> bool {
        self.report
            .as_ref()
            .and_then(|report| report.scan.as_ref())
            .is_some_and(|scan| scan.ended_at_ms.is_none() && scan.pending() != 0)
    }

    fn update_scan_timer(&mut self, cx: &mut Cx) {
        match (self.scan_running(), self.scan_timer.is_empty()) {
            (true, true) => self.scan_timer = cx.start_interval(SCAN_POLL_SECONDS),
            (false, false) => {
                cx.stop_timer(std::mem::take(&mut self.scan_timer));
            }
            _ => {}
        }
    }

    fn sync_scan(&mut self, cx: &mut Cx) {
        let scan = self.report.as_ref().and_then(|report| report.scan.as_ref());
        let card = self.view.widget(cx, ids!(ops_scan_card));
        card.set_visible(cx, scan.is_some());
        let Some(scan) = scan else {
            self.scan_status.clear();
            return;
        };
        self.scan_status.apply(scan, now_ms());
        self.view
            .label(cx, ids!(ops_scan_headline))
            .set_text(cx, &self.scan_status.headline);
        self.view
            .label(cx, ids!(ops_scan_counts))
            .set_text(cx, &self.scan_status.counts);
        let label = self.view.widget(cx, ids!(ops_scan_waiting));
        label.set_text(cx, &self.scan_status.wait);
        label.set_visible(cx, !self.scan_status.wait.is_empty());
    }

    fn sync_summary(&self, cx: &mut Cx) {
        let summary = self
            .report
            .as_ref()
            .and_then(|report| check_summary(&report.freshness));
        let total = summary.as_ref().map(|s| s.checks.total_scopes);
        let inner_summary = summary.filter(|s| s.checks.total_scopes > 0);
        self.view
            .label(cx, ids!(ops_summary_status))
            .set_text(cx, &summary_status(inner_summary.as_ref()));
        let notice = summary_notice(&self.state, total, inner_summary.is_some());
        let message = self.view.widget(cx, ids!(ops_summary_notice));
        message.set_text(cx, notice);
        message.set_visible(cx, !notice.is_empty());
        self.view
            .widget(cx, ids!(ops_summary_data))
            .set_visible(cx, inner_summary.is_some());
        let Some(present_summary) = inner_summary else {
            return;
        };
        self.sync_summary_totals(cx, &present_summary);
        self.sync_breakdown(cx, &present_summary);
    }

    fn sync_summary_totals(&self, cx: &mut Cx, present_summary: &CheckSummary<'_>) {
        let checks = present_summary.checks;
        for (id, count) in [
            (ids!(ops_incomplete_count), present_summary.incomplete),
            (ids!(ops_skipped_count), checks.skipped_regions),
            (ids!(ops_success_count), checks.counts.complete),
        ] {
            self.view.label(cx, id).set_text(cx, &grouped(count));
        }
        self.view
            .widget(cx, ids!(ops_next_steps))
            .set_visible(cx, present_summary.incomplete > 0);
    }

    fn sync_breakdown(&self, cx: &mut Cx, present_summary: &CheckSummary<'_>) {
        let checks = present_summary.checks;
        for (row, label, count) in [
            (
                ids!(ops_denied),
                ids!(ops_denied_count),
                checks.access_denied,
            ),
            (
                ids!(ops_setup),
                ids!(ops_setup_count),
                checks.setup_required,
            ),
            (
                ids!(ops_unavailable),
                ids!(ops_unavailable_count),
                present_summary.unavailable,
            ),
            (
                ids!(ops_unsupported),
                ids!(ops_unsupported_count),
                checks.counts.unsupported,
            ),
            (
                ids!(ops_connection),
                ids!(ops_connection_count),
                checks.dns_failures,
            ),
            (
                ids!(ops_failed_partial),
                ids!(ops_failed_partial_count),
                present_summary.failed_or_partial,
            ),
            (
                ids!(ops_no_result),
                ids!(ops_no_result_count),
                present_summary.no_result,
            ),
        ] {
            self.view.widget(cx, row).set_visible(cx, count > 0);
            if count > 0 {
                self.view.label(cx, label).set_text(cx, &grouped(count));
            }
        }
    }

    fn sync_details(&mut self, cx: &mut Cx) {
        self.view
            .label(cx, ids!(ops_checks_summary))
            .set_text(cx, &api_checks_summary(self.report.as_ref(), &self.state));
        let selected = self.queue_view.filter;
        for (filter, id) in OUTCOME_CARDS {
            style_choice(cx, self.view.button(cx, id), filter == selected);
        }
        self.paint_counts(cx);
        for (filter, id) in QUEUE_TOGGLES {
            style_choice(cx, self.view.button(cx, id), filter == selected);
        }
        style_choice(
            cx,
            self.view.button(cx, ids!(ops_stale)),
            self.queue_view.stale_only,
        );
        self.sync_footprint(cx, self.report.as_ref());
    }

    fn finish_reveal(&mut self) {
        self.next_frame = NextFrame::default();
        if let Some(reveal) = self.reveal.take() {
            self.displayed = Some(reveal.target());
        }
    }

    fn start_reveal(&mut self, cx: &mut Cx) {
        let Some(report) = &self.report else {
            return;
        };
        let target =
            OUTCOME_CARDS.map(|(filter, _)| outcome_count(&report.freshness.counts, filter));
        let sweeps = self.displayed.is_none();
        let from = self.displayed.unwrap_or([0; 6]);
        if self.reduced_motion || (!sweeps && from == target) {
            self.reveal = None;
            self.displayed = Some(target);
            self.next_frame = NextFrame::default();
            return;
        }
        self.displayed = Some(from);
        self.reveal = Some(Reveal::new(&from, &target, sweeps));
        self.next_frame = cx.new_next_frame();
    }

    fn tick(&mut self, cx: &mut Cx, time: f64) {
        let Some(mut reveal) = self.reveal else {
            return;
        };
        reveal.advance(time);
        if reveal.finished() {
            self.displayed = Some(reveal.target());
            self.reveal = None;
        } else {
            self.displayed = Some(reveal.counts());
            self.reveal = Some(reveal);
            self.next_frame = cx.new_next_frame();
        }
        self.paint_counts(cx);
    }

    fn paint_counts(&mut self, cx: &mut Cx) {
        let shown = self.displayed;
        for (index, count_id) in OUTCOME_COUNTS.into_iter().enumerate() {
            let count = shown
                .and_then(|counts| counts.get(index).copied())
                .map_or_else(|| NO_FIGURE.to_owned(), grouped);
            self.view.label(cx, count_id).set_text(cx, &count);
        }
        let total = shown.map_or_else(
            || NO_FIGURE.to_owned(),
            |counts| {
                compact_count(
                    counts
                        .iter()
                        .fold(0, |sum, &count| sum.saturating_add(count)),
                )
            },
        );
        self.view.label(cx, ids!(ring_total)).set_text(cx, &total);
        let fractions = shown.map_or([0.0; 6], |counts| ring_fractions(&counts));
        let sweep = self.reveal.as_ref().map_or(1.0, Reveal::sweep);
        if let Some(mut ring) = self
            .view
            .widget(cx, ids!(outcome_ring))
            .borrow_mut::<OutcomeRing>()
        {
            ring.set_shape(cx, &fractions, sweep);
        }
        self.view.redraw(cx);
    }

    fn sync_footprint(&self, cx: &mut Cx, report: Option<&OperationsReport>) {
        let deployed_mode = crate::data::deployed_only();
        let footprint = FootprintText::new(self.deployed_footprint, report, deployed_mode);
        self.view.label(cx, ids!(ops_footprint_title)).set_text(
            cx,
            FootprintText::title(self.deployed_footprint, deployed_mode),
        );
        for (id, deployed, stored) in [
            (
                ids!(ops_resources_label),
                "Deployed resources",
                "All records",
            ),
            (
                ids!(ops_relation_title),
                "DEPLOYED RELATIONSHIPS",
                "RELATIONSHIP MODEL",
            ),
            (
                ids!(ops_edges_label),
                "Deployed relationships",
                "Relationships",
            ),
            (
                ids!(ops_connected_label),
                "Connected resources",
                "Connected records",
            ),
            (
                ids!(ops_isolated_label),
                "Isolated resources",
                "Isolated records",
            ),
        ] {
            self.view
                .label(cx, id)
                .set_text(cx, if deployed_mode { deployed } else { stored });
        }
        self.view
            .widget(cx, ids!(ops_accounts_regions_row))
            .set_visible(cx, true);
        for (id, value) in [
            (ids!(ops_resources), footprint.resources),
            (ids!(ops_accounts_regions), footprint.accounts_regions),
            (ids!(ops_edges), footprint.edges),
            (ids!(ops_connected), footprint.connected),
            (ids!(ops_isolated), footprint.isolated),
        ] {
            self.view.label(cx, id).set_text(cx, &value);
        }
    }

    fn draw_queue(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        let rows = self
            .report
            .as_ref()
            .map_or(&[][..], |report| report.freshness.rows.as_slice());
        if rows.is_empty() {
            self.draw_empty_queue(cx, list);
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
            let (item, existed) = list.item_with_existed(cx, item_id, id!(ScopeRow));
            Self::draw_queue_item(
                &mut self.painted_outcome,
                cx,
                &item,
                QueueRow {
                    id: item_id,
                    row,
                    existed,
                    epoch,
                },
            );
        }
    }

    fn draw_queue_item(
        painted_outcome: &mut Vec<Option<&'static str>>,
        cx: &mut Cx2d,
        item: &WidgetRef,
        queue_row: QueueRow<'_>,
    ) {
        let QueueRow {
            id,
            row,
            existed,
            epoch,
        } = queue_row;
        item.widget(cx, ids!(open_scope))
            .set_action_data(epoch.map(|item_epoch| ScopeClick {
                epoch: item_epoch,
                action: OperationsAction::OpenScope {
                    account: row.account.clone(),
                    region: row.region.clone(),
                    service: row.service.clone(),
                    operation: row.operation.clone(),
                },
            }));
        item.label(cx, ids!(scope_title)).set_text(cx, &row.scope);
        item.label(cx, ids!(scope_meta))
            .set_text(cx, &Self::queue_meta(row));
        let issue = item.widget(cx, ids!(issue_label));
        issue.set_text(cx, row.issue.as_deref().unwrap_or(""));
        issue.set_visible(cx, row.issue.is_some());
        let outcome = item.label(cx, ids!(outcome_label));
        outcome.set_text(cx, &sentence_case(row.outcome));
        let painted = painted_outcome.get(id).copied().flatten();
        if !existed || painted != Some(row.outcome) {
            let pill = item.view(cx, ids!(outcome_pill));
            style_outcome(cx, outcome, pill, row.outcome);
            crate::investigate::remember_slot(painted_outcome, id, row.outcome);
        }
        item.label(cx, ids!(age_label))
            .set_text(cx, &format!("{} ago", row.age));
        item.draw_all_unscoped(cx);
    }

    fn queue_meta(row: &FreshnessRow) -> String {
        if row.last_complete == "never" {
            format!("Never completed · {}", row.sweep_id)
        } else {
            format!(
                "Last completed {} ago · {}",
                row.last_complete, row.sweep_id
            )
        }
    }

    fn draw_empty_queue(&self, cx: &mut Cx2d, list: &mut PortalList) {
        list.set_item_range(cx, 0, 1);

        while let Some(item_id) = list.next_visible_item(cx) {
            if item_id != 0 {
                continue;
            }
            let item = list.item(cx, item_id, id!(Empty));
            item.label(cx, ids!(empty_message))
                .set_text(cx, &self.empty_text());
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

        if frame_needed(self.reveal.is_some()) {
            self.next_frame = cx.new_next_frame();
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        if let Some(frame) = self.next_frame.is_event(event) {
            self.tick(cx, frame.time);
        }
        if !self.scan_timer.is_empty()
            && self.scan_timer.is_event(event).is_some()
            && self.scan_running()
        {
            self.refresh(cx);
        }
        if matches!(event, Event::Signal) {
            self.drain_worker(cx);
        }
    }
}

impl OutcomeFilter {
    const fn selection(self) -> ScopeOutcomeSelection {
        match self {
            Self::All => ScopeOutcomeSelection::All,
            Self::Excluded => ScopeOutcomeSelection::Excluded,
            Self::DnsFailure => ScopeOutcomeSelection::DnsFailure,
            Self::FailedOrPartial => ScopeOutcomeSelection::FailedOrPartial,
            Self::Complete => ScopeOutcomeSelection::Only(ScopeOutcome::Complete),
            Self::Partial => ScopeOutcomeSelection::Only(ScopeOutcome::Partial),
            Self::Inaccessible => ScopeOutcomeSelection::Only(ScopeOutcome::Inaccessible),
            Self::Unsupported => ScopeOutcomeSelection::Only(ScopeOutcome::Unsupported),
            Self::Failed => ScopeOutcomeSelection::Only(ScopeOutcome::Failed),
            Self::Unobserved => ScopeOutcomeSelection::Only(ScopeOutcome::Unobserved),
        }
    }

    const fn qualifier(self) -> &'static str {
        match self {
            Self::All => "",
            Self::FailedOrPartial => "failed or partial",
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Inaccessible => "inaccessible",
            Self::Unsupported => "unsupported",
            Self::Failed => "failed",
            Self::Unobserved => "unobserved",
            Self::Excluded => "skipped",
            Self::DnsFailure => "DNS failure",
        }
    }
}

fn style_outcome(cx: &mut Cx, mut label: LabelRef, mut pill: ViewRef, outcome: &str) {
    match outcome {
        "complete" => {
            script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.success } });
            script_apply_eval!(cx, pill, { draw_bg +: { border_color: mod.tokens.success } });
        }
        "failed" => {
            script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.danger } });
            script_apply_eval!(cx, pill, { draw_bg +: { border_color: mod.tokens.danger } });
        }
        "partial" | "inaccessible" => {
            script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.warning } });
            script_apply_eval!(cx, pill, { draw_bg +: { border_color: mod.tokens.warning } });
        }
        _ => {
            script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_muted } });
            script_apply_eval!(cx, pill, { draw_bg +: { border_color: mod.tokens.text_muted } });
        }
    }
}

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
    let inner_label = if view.stale_only {
        format!("{label} older than 7 days")
    } else {
        label
    };
    if view.search.is_empty() {
        inner_label
    } else {
        format!("{inner_label} matching “{}”", view.search)
    }
}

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

fn summary_status(summary: Option<&CheckSummary<'_>>) -> String {
    let Some(current) = summary else {
        return String::new();
    };
    let n = current.checks.total_scopes;
    let unit = if n == 1 { "check" } else { "checks" };
    format!("{} {unit}", grouped(n))
}

fn summary_notice(state: &OperationsState, total: Option<u64>, has_summary: bool) -> &'static str {
    match state {
        OperationsState::Error(_) if has_summary => {
            "Could not reload. Showing the last results we could load."
        }
        OperationsState::Error(_) => {
            "Could not load saved results. Check your connection to the inventory and try again."
        }
        OperationsState::Loading if has_summary => "Showing previous results while reloading.",
        OperationsState::Loading | OperationsState::Unconfigured => "Waiting for saved results…",
        OperationsState::Ready if total.is_none() => {
            "The saved counts do not add up. Ask the inventory owner to review them."
        }
        OperationsState::Ready if total == Some(0) => {
            "No checks have been saved yet. Ask the inventory owner when collection will run."
        }
        OperationsState::Ready => "",
    }
}

struct CheckSummary<'a> {
    checks: &'a FreshnessPanel,
    incomplete: u64,
    unavailable: u64,
    failed_or_partial: u64,
    no_result: u64,
}

// The queue can be searched, filtered and capped. Only the full report can tell us
// which checks were deliberately skipped and which still need attention.
fn check_summary(checks: &FreshnessPanel) -> Option<CheckSummary<'_>> {
    let counts = checks.counts;
    let unavailable = counts
        .inaccessible
        .checked_sub(checks.access_denied)?
        .checked_sub(checks.setup_required)?;
    let not_observed = counts.unobserved.checked_sub(checks.skipped_regions)?;
    let no_result = not_observed.checked_sub(checks.dns_failures)?;
    let failed_or_partial = counts.failed.checked_add(counts.partial)?;
    let incomplete = failed_or_partial
        .checked_add(counts.inaccessible)?
        .checked_add(counts.unsupported)?
        .checked_add(not_observed)?;
    let total = incomplete
        .checked_add(checks.skipped_regions)?
        .checked_add(counts.complete)?;
    (total == checks.total_scopes).then_some(CheckSummary {
        checks,
        incomplete,
        unavailable,
        failed_or_partial,
        no_result,
    })
}

fn api_checks_summary(report: Option<&OperationsReport>, state: &OperationsState) -> String {
    let Some(present_report) = report else {
        return match state {
            OperationsState::Loading => {
                "Loading API check total across services and regions.".to_owned()
            }
            OperationsState::Unconfigured | OperationsState::Ready | OperationsState::Error(_) => {
                "API check total unavailable.".to_owned()
            }
        };
    };
    if check_summary(&present_report.freshness).is_none() {
        return "API check total unavailable because saved outcome counts do not reconcile."
            .to_owned();
    }
    let provenance = match state {
        OperationsState::Error(_) | OperationsState::Loading => "Last loaded report: ",
        OperationsState::Unconfigured | OperationsState::Ready => "",
    };
    let mut summary = format!(
        "{provenance}{} API checks across services and regions.",
        grouped(present_report.freshness.total_scopes)
    );
    if present_report.freshness.truncated {
        summary.push_str(&format!(
            " Queue shows {} matching rows.",
            grouped(u64::try_from(present_report.freshness.rows.len()).unwrap_or(u64::MAX))
        ));
    }
    if matches!(state, OperationsState::Error(_)) {
        summary.push_str(" Latest refresh failed.");
    } else if matches!(state, OperationsState::Loading) {
        summary.push_str(" Refresh in progress.");
    }
    summary.push_str(" Unobserved can include intentionally skipped checks.");
    summary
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
                border_color: #25414d, border_color_hover: #x3e777b, border_color_focus: #25414d
            }
            draw_text +: {color: #c9d8dc, color_focus: #c9d8dc}
        });
    }
}

const fn outcome_count(counts: &ScopeOutcomeCounts, filter: OutcomeFilter) -> u64 {
    match filter {
        OutcomeFilter::Complete => counts.complete,
        OutcomeFilter::Partial => counts.partial,
        OutcomeFilter::Inaccessible => counts.inaccessible,
        OutcomeFilter::Unsupported => counts.unsupported,
        OutcomeFilter::Failed => counts.failed,
        OutcomeFilter::Unobserved => counts.unobserved,
        OutcomeFilter::All
        | OutcomeFilter::FailedOrPartial
        | OutcomeFilter::Excluded
        | OutcomeFilter::DnsFailure => 0,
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
    let converted_now_ms =
        i64::try_from(now_ms).map_err(|_| "system clock value is too large".to_owned())?;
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
            .scope_freshness_matching_before(
                converted_now_ms,
                SCOPE_LIMIT,
                &query,
                view.stale_only
                    .then(|| converted_now_ms.saturating_sub(STALE_AGE_MS)),
            )
            .await
            .map_err(|error| error.to_string())?;
        let scan = snapshot
            .scan_progress()
            .await
            .map_err(|error| error.to_string())?;
        Ok::<_, String>(OperationsReport {
            freshness: FreshnessPanel::from_report(&report),
            counts,
            lod,
            scan,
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
