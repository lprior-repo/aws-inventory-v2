use cmdb_ui::freshness::FreshnessPanel;
use cmdb_view::Database;
use inventory_read::model::{DatabaseCounts, LodSummary, ScopeOutcomeCounts};
use makepad_widgets::makepad_platform::thread::SignalToUI;
use makepad_widgets::*;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::runtime::Builder;

const SCOPE_LIMIT: usize = 250;
const REPORT_TIMEOUT: Duration = Duration::from_secs(20);
const OPERATIONS_ACTIONS: [(OutcomeFilter, &str, &[LiveId]); 6] = [
    (OutcomeFilter::Complete, "COMPLETE", ids!(outcome_complete)),
    (OutcomeFilter::Partial, "PARTIAL", ids!(outcome_partial)),
    (
        OutcomeFilter::Inaccessible,
        "INACCESSIBLE",
        ids!(outcome_inaccessible),
    ),
    (
        OutcomeFilter::Unsupported,
        "UNSUPPORTED",
        ids!(outcome_unsupported),
    ),
    (OutcomeFilter::Failed, "FAILED", ids!(outcome_failed)),
    (
        OutcomeFilter::Unobserved,
        "UNOBSERVED",
        ids!(outcome_unobserved),
    ),
];

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.OperationsMetric = ButtonFlatter{
        width: Fill height: 74
        align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 13 right: 10 top: 0 bottom: 0}
        text: "0  COMPLETE"
        draw_bg +: {
            color: #102735
            color_hover: #153342
            color_down: #19404b
            border_color: #25414d
            border_color_hover: #3e777b
            border_color_down: #55d9cb
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: #f1f7f7
            color_hover: #ffffff
            color_down: #ffffff
            text_style: theme.font_bold{font_size: theme.type_label_s_size}
        }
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
                    draw_text.color: #f0c27b
                    draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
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
                text: "OPEN REGION"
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
                    text_style +: {font_size: theme.type_label_s_size}
                }
            }
        }
    }

    let OperationsEmpty = View{
        width: Fill height: 112
        align: Center
        empty_message := Label{
            width: Fill height: Fit
            text: "Loading fleet operations…"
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
                Label{
                    width: Fill height: Fit
                    text: "Fleet Operations"
                    draw_text.color: #edf6f5
                    draw_text.text_style: theme.font_title_m
                }
                Label{
                    width: Fill height: Fit
                    text: "Coverage, collection health, and the next scopes to investigate"
                    draw_text.color: #8da5af
                    draw_text.text_style: theme.font_body_s
                }
            }
            refresh_ops := ButtonFlatter{
                width: 116 height: 34
                text: "REFRESH"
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
                    text_style +: {font_size: theme.type_label_s_size}
                }
            }
        }
        View{
            width: Fill height: Fit
            flow: Right spacing: 9
            outcome_complete := mod.widgets.OperationsMetric{text: "0  COMPLETE"}
            outcome_partial := mod.widgets.OperationsMetric{text: "0  PARTIAL"}
            outcome_inaccessible := mod.widgets.OperationsMetric{text: "0  INACCESSIBLE"}
            outcome_unsupported := mod.widgets.OperationsMetric{text: "0  UNSUPPORTED"}
            outcome_failed := mod.widgets.OperationsMetric{text: "0  FAILED"}
            outcome_unobserved := mod.widgets.OperationsMetric{text: "0  UNOBSERVED"}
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
                    flow: Right spacing: 12
                    align: Align{y: 0.5}
                    View{
                        width: Fill height: Fit
                        flow: Down spacing: 3
                        Label{
                            width: Fill height: Fit
                            text: "Actionable scope queue"
                            draw_text.color: #e2eded
                            draw_text.text_style: theme.font_title_s
                        }
                        ops_status := Label{
                            width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                            text: "Needs attention selected · loading scope coverage…"
                            draw_text.color: #849ca6
                            draw_text.text_style: theme.font_body_s
                        }
                    }
                    ops_outcome_all := ButtonFlatter{
                        width: 60 height: 28 text: "ALL"
                        draw_text.color: #a9c0c6
                        draw_text.color_hover: #ffffff
                        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                    }
                    ops_outcome_actionable := ButtonFlatter{
                        width: 112 height: 28 text: "NEEDS ATTENTION"
                        draw_text.color: #f1c27b
                        draw_text.color_hover: #ffffff
                        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                    }
                }
                View{
                    width: Fill height: 36
                    flow: Right spacing: 8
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
                }
                View{
                    width: Fill height: 23
                    flow: Right spacing: 12
                    Label{width: Fill height: Fit text: "SCOPE / SWEEP" draw_text.color: #78919a draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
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
                    width: Fill height: Fit text: "INVENTORY FOOTPRINT"
                    draw_text.color: #83a0aa
                    draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                }
                View{width: Fill height: Fit flow: Right
                    Label{width: Fill height: Fit text: "Resources" draw_text.color: #a0b5bc draw_text.text_style: theme.font_body_s}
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
                    Label{width: Fill height: Fit text: "Connected" draw_text.color: #a0b5bc draw_text.text_style: theme.font_body_s}
                    ops_connected := Label{width: Fit height: Fit text: "—" draw_text.color: #eff6f5 draw_text.text_style: theme.font_bold}
                }
                View{width: Fill height: Fit flow: Right
                    Label{width: Fill height: Fit text: "Isolated" draw_text.color: #a0b5bc draw_text.text_style: theme.font_body_s}
                    ops_isolated := Label{width: Fit height: Fit text: "—" draw_text.color: #eff6f5 draw_text.text_style: theme.font_bold}
                }
                ops_footnote := Label{
                    width: Fill height: Fit max_lines: 3 text_overflow: Ellipsis
                    text: "Waiting for PostgreSQL coverage data."
                    draw_text.color: #78919a
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutcomeFilter {
    All,
    #[default]
    Actionable,
    Complete,
    Partial,
    Inaccessible,
    Unsupported,
    Failed,
    Unobserved,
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
pub struct OperationsReport {
    pub freshness: FreshnessPanel,
    pub counts: DatabaseCounts,
    pub lod: LodSummary,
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
    Refresh { target: String, request: u64 },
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

impl OperationsWorker {
    fn start(signal: SignalToUI) -> Self {
        let (commands, receiver) = mpsc::sync_channel(1);
        let (events, results) = mpsc::sync_channel(1);
        let thread = thread::spawn(move || {
            let runtime = Builder::new_current_thread().enable_all().build();
            while let Ok(command) = receiver.recv() {
                match command {
                    Command::Stop => break,
                    Command::Refresh { target, request } => {
                        let result = match &runtime {
                            Ok(runtime) => runtime.block_on(async {
                                tokio::time::timeout(REPORT_TIMEOUT, load_report(&target)).await
                            }),
                            Err(error) => {
                                tracing::error!(error = %error, "operations worker runtime unavailable");
                                if events
                                    .send(ResultEvent {
                                        request,
                                        result: Err(
                                            "Operations worker runtime unavailable".to_owned()
                                        ),
                                    })
                                    .is_err()
                                {
                                    break;
                                }
                                signal.set();
                                continue;
                            }
                        };
                        let result = match result {
                            Ok(result) => result,
                            Err(_) => {
                                Err("Operations report timed out after 20 seconds".to_owned())
                            }
                        };
                        if events.send(ResultEvent { request, result }).is_err() {
                            break;
                        }
                        signal.set();
                    }
                }
            }
        });
        Self {
            commands,
            results: Some(results),
            thread: Some(thread),
        }
    }

    fn refresh(&self, target: String, request: u64) -> Result<(), String> {
        self.commands
            .try_send(Command::Refresh { target, request })
            .map_err(|error| match error {
                TrySendError::Full(_) => "An operations refresh is already queued".to_owned(),
                TrySendError::Disconnected(_) => "Operations worker stopped".to_owned(),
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
    search: String,
    #[rust]
    outcome_filter: OutcomeFilter,
    #[rust]
    visible_rows: Vec<usize>,
}

impl OperationsPanel {
    pub fn set_database(&mut self, cx: &mut Cx, target: Option<&str>) {
        if self.database_target.as_deref() == target {
            return;
        }
        self.database_target = target.map(str::to_owned);
        self.report = None;
        self.in_flight = None;
        self.refresh_after_current = false;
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
        if !self.loaded && !self.loading {
            self.refresh(cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Cx) {
        let Some(target) = self.database_target.clone() else {
            self.state = OperationsState::Error("Database URL is not configured".to_owned());
            self.loading = false;
            self.loaded = true;
            self.sync(cx);
            return;
        };
        if self.loading {
            self.refresh_after_current = true;
            return;
        }
        let Some(request) = self.next_request.checked_add(1) else {
            self.state = OperationsState::Error("Operations request sequence exhausted".to_owned());
            self.sync(cx);
            return;
        };
        self.next_request = request;
        if self
            .worker
            .as_ref()
            .is_some_and(OperationsWorker::is_finished)
        {
            self.worker = None;
        }
        let worker = self
            .worker
            .get_or_insert_with(|| OperationsWorker::start(SignalToUI::default()));
        match worker.refresh(target, request) {
            Ok(()) => {
                self.in_flight = Some(request);
                self.loading = true;
                self.state = OperationsState::Loading;
                self.view.redraw(cx);
            }
            Err(error) => {
                self.state = OperationsState::Error(error);
                self.loaded = true;
                self.view.redraw(cx);
            }
        }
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
            self.search = search.trim().to_owned();
            self.rebuild_visible_rows();
            self.sync(cx);
        }
        if self.view.button(cx, ids!(ops_outcome_all)).clicked(actions) {
            self.set_outcome_filter(cx, OutcomeFilter::All);
        }
        if self
            .view
            .button(cx, ids!(ops_outcome_actionable))
            .clicked(actions)
        {
            self.set_outcome_filter(cx, OutcomeFilter::Actionable);
        }
        let selected_filter = OPERATIONS_ACTIONS
            .iter()
            .find(|(_, _, id)| self.view.button(cx, id).clicked(actions))
            .map(|(filter, _, _)| *filter);
        if let Some(filter) = selected_filter {
            self.set_outcome_filter(cx, filter);
        }
        let queue = self.view.portal_list(cx, ids!(queue));
        for (item_id, item) in queue.items_with_actions(actions) {
            if !item.button(cx, ids!(open_scope)).clicked(actions) {
                continue;
            }
            let index = self.visible_rows.get(item_id)?;
            let row = self.report.as_ref()?.freshness.rows.get(*index)?;
            return Some(OperationsAction::OpenScope {
                account: row.account.clone(),
                region: row.region.clone(),
                service: row.service.clone(),
                operation: row.operation.clone(),
            });
        }
        None
    }

    pub fn set_outcome_filter(&mut self, cx: &mut Cx, filter: OutcomeFilter) {
        self.outcome_filter = filter;
        self.rebuild_visible_rows();
        self.sync(cx);
    }

    fn drain_worker(&mut self, cx: &mut Cx) {
        let event = match self.worker.as_ref().map(OperationsWorker::try_result) {
            Some(Ok(event)) => event,
            Some(Err(())) => {
                self.worker = None;
                self.in_flight = None;
                self.loading = false;
                self.loaded = true;
                self.state = OperationsState::Error("Operations worker stopped".to_owned());
                self.sync(cx);
                return;
            }
            None => None,
        };
        let Some(event) = event else {
            return;
        };
        let was_current = self.in_flight == Some(event.request);
        if was_current {
            self.in_flight = None;
            self.loading = false;
            self.loaded = true;
            match event.result {
                Ok(report) => {
                    self.report = Some(report);
                    self.state = OperationsState::Ready;
                    self.rebuild_visible_rows();
                }
                Err(error) => {
                    self.state = OperationsState::Error(error);
                }
            }
        }
        if was_current && self.refresh_after_current {
            self.refresh_after_current = false;
            self.loading = false;
            self.refresh(cx);
            return;
        }
        self.sync(cx);
    }

    fn rebuild_visible_rows(&mut self) {
        self.visible_rows.clear();
        let Some(report) = &self.report else {
            return;
        };
        let search = self.search.to_lowercase();
        report
            .freshness
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| self.outcome_filter.matches(row.outcome))
            .filter(|(_, row)| {
                search.is_empty()
                    || row.scope.to_lowercase().contains(&search)
                    || row.sweep_id.to_lowercase().contains(&search)
            })
            .map(|(index, _)| index)
            .take(SCOPE_LIMIT)
            .for_each(|index| self.visible_rows.push(index));
    }

    fn status_text(&self) -> String {
        match &self.state {
            OperationsState::Unconfigured => "Waiting for PostgreSQL coverage data".to_owned(),
            OperationsState::Loading => "Refreshing bounded scope coverage…".to_owned(),
            OperationsState::Error(error) => format!("Operations data unavailable · {error}"),
            OperationsState::Ready => {
                let Some(report) = &self.report else {
                    return "No operations report available".to_owned();
                };
                if report.freshness.total_scopes == 0 {
                    return "No sweep scopes found · run a sweep to populate coverage".to_owned();
                }
                if self.visible_rows.is_empty() {
                    if report.freshness.truncated {
                        return format!(
                            "No matches among the first {} of {} scopes · refine filters or refresh",
                            report.freshness.rows.len(),
                            report.freshness.total_scopes
                        );
                    }
                    return "No scopes match this search and outcome filter".to_owned();
                }
                if report.freshness.truncated {
                    format!(
                        "{} matching scopes in the first {} of {} scopes · result is capped at {SCOPE_LIMIT}",
                        self.visible_rows.len(),
                        report.freshness.rows.len(),
                        report.freshness.total_scopes
                    )
                } else {
                    let filter = match self.outcome_filter {
                        OutcomeFilter::All => "ALL OUTCOMES",
                        OutcomeFilter::Actionable => "NEEDS ATTENTION",
                        selection => OPERATIONS_ACTIONS
                            .iter()
                            .find_map(|(outcome, caption, _)| {
                                (*outcome == selection).then_some(*caption)
                            })
                            .unwrap_or_default(),
                    };
                    format!(
                        "{} scopes · {} shown · {filter} · oldest observation first",
                        report.freshness.total_scopes,
                        self.visible_rows.len()
                    )
                }
            }
        }
    }

    fn sync(&mut self, cx: &mut Cx) {
        self.view
            .label(cx, ids!(ops_status))
            .set_text(cx, &self.status_text());
        let Some(report) = &self.report else {
            for (_, caption, id) in OPERATIONS_ACTIONS {
                self.view
                    .button(cx, id)
                    .set_text(cx, &format!("0  {caption}"));
            }
            return;
        };
        let counts = report.freshness.counts;
        for (filter, caption, id) in OPERATIONS_ACTIONS {
            let count = outcome_count(counts, filter);
            self.view
                .button(cx, id)
                .set_text(cx, &format!("{count}  {caption}"));
        }
        self.view
            .label(cx, ids!(ops_resources))
            .set_text(cx, &report.counts.resources.to_string());
        self.view.label(cx, ids!(ops_accounts_regions)).set_text(
            cx,
            &format!("{} / {}", report.counts.accounts, report.counts.regions),
        );
        self.view
            .label(cx, ids!(ops_edges))
            .set_text(cx, &report.lod.edges.to_string());
        self.view
            .label(cx, ids!(ops_connected))
            .set_text(cx, &report.lod.connected_resources.to_string());
        self.view
            .label(cx, ids!(ops_isolated))
            .set_text(cx, &report.lod.isolated_resources.to_string());
        let footnote = if report.freshness.truncated {
            format!(
                "{} scopes total · at most {SCOPE_LIMIT} are listed. Search and filters apply to this bounded queue.",
                report.freshness.total_scopes
            )
        } else {
            "Scope outcomes come from the latest stored sweep result; last-complete age is independent of the latest attempt.".to_owned()
        };
        self.view
            .label(cx, ids!(ops_footnote))
            .set_text(cx, &footnote);
        self.view.redraw(cx);
    }

    fn draw_queue(&self, cx: &mut Cx2d, list: &mut PortalList) {
        if self.visible_rows.is_empty() {
            list.set_item_range(cx, 0, 1);
            while let Some(item_id) = list.next_visible_item(cx) {
                let item = list.item(cx, item_id, id!(Empty));
                item.label(cx, ids!(empty_message))
                    .set_text(cx, &self.status_text());
                item.draw_all_unscoped(cx);
            }
            return;
        }
        let Some(report) = &self.report else {
            return;
        };
        list.set_item_range(cx, 0, self.visible_rows.len());
        while let Some(item_id) = list.next_visible_item(cx) {
            let Some(row_index) = self.visible_rows.get(item_id) else {
                continue;
            };
            let Some(row) = report.freshness.rows.get(*row_index) else {
                continue;
            };
            let item = list.item(cx, item_id, id!(ScopeRow));
            item.label(cx, ids!(scope_title)).set_text(cx, &row.scope);
            item.label(cx, ids!(scope_meta)).set_text(
                cx,
                &format!(
                    "latest sweep {} · last complete {}",
                    row.sweep_id, row.last_complete
                ),
            );
            item.label(cx, ids!(outcome_label))
                .set_text(cx, &row.outcome.to_uppercase());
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
    fn matches(self, outcome: &str) -> bool {
        match self {
            Self::All => true,
            Self::Actionable => outcome != "complete",
            Self::Complete => outcome == "complete",
            Self::Partial => outcome == "partial",
            Self::Inaccessible => outcome == "inaccessible",
            Self::Unsupported => outcome == "unsupported",
            Self::Failed => outcome == "failed",
            Self::Unobserved => outcome == "unobserved",
        }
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
        OutcomeFilter::All | OutcomeFilter::Actionable => 0,
    }
}

async fn load_report(target: &str) -> Result<OperationsReport, String> {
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
    let result = async {
        let counts = snapshot.counts().await.map_err(|error| error.to_string())?;
        let lod = snapshot
            .lod_summary()
            .await
            .map_err(|error| error.to_string())?;
        let report = snapshot
            .scope_freshness(now_ms, SCOPE_LIMIT)
            .await
            .map_err(|error| error.to_string())?;
        Ok::<_, String>(OperationsReport {
            freshness: FreshnessPanel::from_report(&report),
            counts,
            lod,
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
