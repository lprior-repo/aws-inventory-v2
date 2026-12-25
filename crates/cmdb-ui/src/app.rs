#[path = "app/actions.rs"]
mod actions;
#[path = "app/command_palette.rs"]
mod command_palette;
#[path = "app/exploration.rs"]
mod exploration;
#[path = "app/frame_harness.rs"]
mod frame_harness;
mod ontology;
#[path = "app/requests.rs"]
mod requests;
#[path = "app/sql_action.rs"]
mod sql_action;
#[path = "app/workspace.rs"]
mod workspace;
use actions::*;
use makepad_widgets::makepad_platform::thread::SignalToUI;
use makepad_widgets::*;

use crate::data::Filter;
use crate::frame_time::FrameTimeRecorder;
use crate::table::{ChangedWithin, ResourceTable};
use crate::tips::TipRequest;
use crate::worker::{DataWorker, WorkerConfig, WorkerEvent};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ViewMode {
    #[default]
    Table,
    Graph,
    Estate,
    Fleet,
    Investigation,
    Saved,
    Overview,
    Ontology,
}

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
    #[rust]
    view_mode: ViewMode,
    /// The window's width in points at the last geometry change; 0 until one arrives.
    #[rust]
    window_width: f64,
    /// The window's height in points at the last geometry change; 0 until one arrives.
    #[rust]
    window_height: f64,
    /// Whether the canvas gesture hint has moved to the footer for a compact window.
    #[rust]
    hint_in_footer: bool,
    #[rust]
    workspace_chrome_state: Option<(ViewMode, bool, bool, bool)>,
    #[rust]
    compact_layout: bool,
    #[rust]
    compact_inspector_open: bool,
    #[rust]
    map_focus: bool,
    /// The explorer panel's open state; `None` follows the window width.
    #[rust]
    explore_panel_pref: Option<bool>,
    /// The find box's text and the match Enter last landed on.
    #[rust]
    explore_find_query: String,
    #[rust]
    explore_find_at: Option<usize>,
    /// The last explorer request ticket handed out.
    #[rust]
    explore_ticket: u64,
    /// Whether the panel's Neighbours and Legend bodies are collapsed.
    #[rust]
    explore_neighbours_closed: bool,
    #[rust]
    explore_legend_closed: bool,
    #[rust]
    focus_search_after_draw: bool,
    #[rust]
    reduced_motion: bool,
    #[rust]
    scene_frame: NextFrame,
    #[rust]
    scene_started: Option<f64>,
    #[rust]
    expanded_tags: Option<String>,
    #[rust]
    copy_feedback: Timer,
    #[rust]
    map_history: std::collections::VecDeque<crate::data::Row>,
    #[rust]
    map_direction: crate::map_filter::Direction,
    #[rust]
    topology_worker: crate::topology_worker::Worker,
    #[rust]
    topology_path: crate::topology_path::TopologyPath,
    #[rust]
    topology_impact: crate::topology_impact::TopologyImpact,
    #[rust]
    comparison_path_queued: bool,
    /// Explicit neighborhood exploration temporarily hides path/impact overlays
    /// without discarding their endpoints or pending state.
    #[rust]
    topology_overlay_hidden: bool,
    #[rust]
    investigation_override: Option<crate::workflows::Bookmark>,
    #[rust]
    worker: Option<DataWorker>,
    #[rust]
    sql_action: sql_action::SqlAction,
    #[rust]
    worker_config: Option<WorkerConfig>,
    #[rust]
    graph_access_error: Option<String>,
    #[rust]
    signal: SignalToUI,
    #[rust]
    completion_poll: Timer,
    #[rust]
    retry_worker: bool,
    #[rust]
    shutting_down: bool,
    #[rust]
    frame_time_recorder: Option<FrameTimeRecorder>,
    #[rust]
    frame_harness: Option<crate::frame_harness::FrameHarness>,
    /// The text the palette last matched, so matches are computed only on change.
    #[rust]
    palette_query: String,
    #[rust]
    palette_items: Vec<crate::palette::PaletteItem>,
    /// The highlighted result row.
    #[rust]
    palette_cursor: usize,
    /// Whether the palette's open and close fade snaps, as Reduce motion sets
    /// it. Off until the toggle is turned on, when the palette fades for 120ms.
    #[rust]
    palette_fade_snaps: bool,
    /// Draws left to give the palette's input the keyboard after it opens.
    #[rust]
    focus_palette_attempts: u8,
    /// The explorer's accumulated graph for the Relationships canvas.
    #[rust]
    explore: crate::explore::ExploreGraph,
    /// The loads the explorer waits for, routed by root and generation.
    #[rust]
    explore_pending: crate::explore::pending::Pendings,
    #[rust]
    explore_outbox: crate::explore::pending::Outbox<exploration::Load>,
    /// The stack the explorer has selected, by its stable id.
    #[rust]
    explore_stack: Option<String>,
    /// The first answer the explorer was seeded with; Start over returns to it.
    #[rust]
    explore_seed: Option<crate::explore::Hood>,
    /// The rows of the seed's answer, by key: Start over restores them after collapses.
    #[rust]
    explore_seed_rows: std::collections::BTreeMap<String, crate::data::Row>,
    /// Rows the explorer has seen, by key, for selection and expansion.
    #[rust]
    explore_rows: std::collections::BTreeMap<String, crate::data::Row>,
    /// Set by a seed so the next draw reframes the graph instead of keeping the camera.
    #[rust]
    explore_reframe: bool,
    /// The row of a seed that did not load; the Retry control seeds it again.
    #[rust]
    explore_failed: Option<crate::data::Row>,
    /// The Ontology tab's schema read and its selection.
    #[rust]
    ontology: crate::ontology::ui::OntologyScreen,
}

impl App {
    fn table(&self, cx: &mut Cx) -> WidgetRef {
        self.ui.widget(cx, ids!(table))
    }

    fn filter(&self, cx: &mut Cx) -> Filter {
        self.table(cx)
            .borrow::<ResourceTable>()
            .map_or_else(Filter::default, |table| table.filter())
    }

    fn set_query(&mut self, cx: &mut Cx, query: &str) {
        let mut filter = self.filter(cx);
        filter.query = query.trim().to_owned();
        self.request_filter(cx, filter);
    }

    fn set_tag(&mut self, cx: &mut Cx, tag: Option<inventory_read::model::TagFilter>) {
        let mut filter = self.filter(cx);
        filter.tag = tag;
        self.request_filter(cx, filter);
    }

    fn refresh(&mut self, cx: &mut Cx) {
        crate::chrome::sync_chrome(&self.ui, cx, self.expanded_tags.as_deref());
        self.sync_view(cx);
    }

    fn set_view_mode(&mut self, cx: &mut Cx, mode: ViewMode) {
        if self.view_mode != mode {
            if self.view_mode == ViewMode::Graph {
                self.map_focus = false;
            }
            cx.set_key_focus(Area::Empty);
            self.focus_search_after_draw = false;
            self.view_mode = mode;
            self.sync_view(cx);
            self.activate_workspace(cx);
            if !self.reduced_motion {
                self.scene_started = None;
                self.paint_scene_accent(cx, 1.0);
                self.scene_frame = cx.new_next_frame();
            }
        }
    }

    fn paint_scene_accent(&self, cx: &mut Cx, emphasis: f64) {
        let mut line = self.ui.view(cx, ids!(scene_motion));
        let emphasis = crate::dag::view::f32_of(emphasis);
        let color = vec4(
            0.14 + 0.25 * emphasis,
            0.19 + 0.59 * emphasis,
            0.27 + 0.73 * emphasis,
            1.0,
        );
        script_apply_eval!(cx, line, {draw_bg +: {color: #(color)}});
        line.redraw(cx);
    }

    fn animate_scene(&mut self, cx: &mut Cx, event: &Event) {
        let Some(frame) = self.scene_frame.is_event(event) else {
            return;
        };
        let start = *self.scene_started.get_or_insert(frame.time);
        let progress = ((frame.time - start) / 0.24).clamp(0.0, 1.0);
        self.paint_scene_accent(cx, (1.0 - progress).powi(3));
        self.scene_frame = if progress < 1.0 {
            cx.new_next_frame()
        } else {
            NextFrame::default()
        };
    }

    fn sync_view(&mut self, cx: &mut Cx) {
        self.sync_workspace(cx);
        let graph = self.view_mode == ViewMode::Graph;
        self.sync_panes(cx);
        if graph {
            let drawn = self.explore_drawn();
            let reframe = std::mem::take(&mut self.explore_reframe);
            let keep_camera = !reframe;
            let portable = self
                .worker_config
                .as_ref()
                .is_some_and(|config| config.portable.is_some());
            let source = match self.worker_config.as_ref() {
                Some(config) if config.portable.is_some() => "Portable offline",
                Some(config) if config.graph_url.is_some() && config.graph_name.is_some() => {
                    "FalkorDB"
                }
                Some(config) if config.graph_url.is_some() || config.graph_name.is_some() => {
                    "Graph setup"
                }
                _ => "PostgreSQL",
            };
            let overlay = if portable {
                None
            } else {
                self.topology_graph().map(|graph| {
                    let label = if self.topology_impact.graph().is_some() {
                        "PostgreSQL · incoming reachability evidence"
                    } else {
                        "PostgreSQL · directed path evidence"
                    };
                    (graph, label)
                })
            };
            let explored = match (&drawn, overlay.is_none()) {
                (Some((graph, marks)), true) => Some(crate::graph_view::Explored {
                    graph,
                    marks,
                    keep_camera,
                    stack: self.explore_stack.clone(),
                }),
                _ => None,
            };
            let marks = drawn.as_ref().map(|(_, marks)| marks.clone());
            crate::graph_view::sync(&self.ui, cx, source, overlay, self.map_direction, explored);
            if reframe && drawn.is_some() {
                self.focus_explore_root(cx);
            }
            self.sync_explore_controls(cx, marks.as_ref());
            self.ui
                .button(cx, ids!(map_back))
                .set_enabled(cx, !self.map_history.is_empty());
            self.sync_topology_path(cx);
            self.sync_topology_impact(cx);
        }
        let graph_flag = usize::from(graph);
        script_eval!(cx, { mod.state.graph_view = #(graph_flag) });
    }

    fn reset_filters(&mut self, cx: &mut Cx) {
        let filter = Filter::default();
        self.sync_filter_inputs(cx, &filter);
        self.request_filter(cx, filter);
        self.set_changed_within(cx, ChangedWithin::Any);
    }

    /// Applies a CHANGED rail window to the loaded rows and redraws the rail.
    fn set_changed_within(&mut self, cx: &mut Cx, window: ChangedWithin) {
        if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
            table.set_changed_within(cx, window);
        }
        self.refresh(cx);
    }
    fn start_worker(&mut self, cx: &mut Cx) {
        let config = self
            .worker_config
            .as_ref()
            .map_or_else(crate::cli::startup_config, Clone::clone);
        self.start_worker_with_config(cx, config);
    }

    fn drain_worker(&mut self, cx: &mut Cx) {
        self.sql_action.drain(cx, &self.ui);
        let events = match &self.worker {
            Some(worker) => worker.drain(),
            None => Vec::new(),
        };
        events
            .into_iter()
            .for_each(|event| self.apply_worker_event(cx, event));
    }

    fn apply_worker_event(&mut self, cx: &mut Cx, event: WorkerEvent) {
        match event {
            WorkerEvent::Snapshot {
                counts,
                rows,
                total,
                has_more,
                error,
            } => {
                let complete = error.is_none() && !has_more;
                self.apply_snapshot(cx, counts, rows, total, has_more, error);
                self.request_more(cx);
                if complete {
                    self.start_pending_ontology(cx);
                }
            }
            WorkerEvent::PortableRejected {
                error,
                preserve_view,
            } => {
                self.retry_worker = true;
                if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                    table.apply_portable_error(cx, error.clone(), preserve_view);
                }
                self.sync_overview_rows(cx);
                if !preserve_view {
                    self.sync_estate_map(cx);
                    self.investigation_override = None;
                    if let Some(mut panel) = self
                        .ui
                        .widget(cx, ids!(investigation_panel))
                        .borrow_mut::<crate::investigate::InvestigationPanel>()
                    {
                        panel.clear_record(cx);
                    }
                    self.apply_graph_event(cx, crate::data::Graph::default(), Some(error));
                }
                crate::chrome::sync_chrome(&self.ui, cx, self.expanded_tags.as_deref());
                return;
            }
            WorkerEvent::PageMore {
                filter,
                rows,
                has_more,
                error,
            } => {
                let succeeded = error.is_none();
                let complete = succeeded && !has_more;
                let accepted = self
                    .table(cx)
                    .borrow_mut::<ResourceTable>()
                    .is_some_and(|mut table| table.apply_more(cx, &filter, rows, has_more, error));
                if accepted {
                    self.sync_overview_rows(cx);
                }
                if accepted && succeeded {
                    self.request_more(cx);
                }
                if accepted && complete {
                    self.start_pending_ontology(cx);
                }
                crate::chrome::sync_chrome(&self.ui, cx, self.expanded_tags.as_deref());
                return;
            }
            WorkerEvent::GraphStatus { error } => self.apply_worker_graph_status(cx, error),
            WorkerEvent::Graph { graph, error } => {
                let successful = error.is_none();
                let accepted = self.apply_graph_event(cx, graph, error);
                if accepted && successful {
                    self.graph_access_error = None;
                }
            }
            WorkerEvent::ExploreAnswer { ticket, outcome } => {
                self.apply_explore_outcome(cx, ticket, outcome);
            }
            WorkerEvent::HarnessGraph {
                graph,
                resources,
                edges,
            } => return self.apply_harness_graph(cx, graph, resources, edges),
            WorkerEvent::Estate { estate, error } => {
                if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                    table.apply_estate(cx, estate, error);
                }
                self.sync_estate_map(cx);
                crate::chrome::sync_chrome(&self.ui, cx, self.expanded_tags.as_deref());
                return;
            }
            WorkerEvent::Ontology {
                model,
                samples,
                error,
            } => {
                self.apply_ontology_event(cx, model, samples, error);
                return;
            }
        }
        self.refresh(cx);
    }

    fn apply_snapshot(
        &mut self,
        cx: &mut Cx,
        counts: crate::data::Counts,
        rows: Vec<crate::data::Row>,
        total: u64,
        has_more: bool,
        error: Option<String>,
    ) {
        self.retry_worker = error.is_some();
        if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
            table.apply_snapshot(cx, counts, rows, total, has_more, error.clone());
        }
        if error.is_none()
            && let Some(mut panel) = self
                .ui
                .widget(cx, ids!(investigation_panel))
                .borrow_mut::<crate::investigate::InvestigationPanel>()
        {
            panel.mark_stale();
        }
        if matches!(self.view_mode, ViewMode::Investigation | ViewMode::Saved) {
            self.activate_workspace(cx);
        }
        self.sync_overview_rows(cx);
        match error {
            Some(error) => {
                self.apply_graph_event(
                    cx,
                    crate::data::Graph::default(),
                    Some(format!("database unavailable · {error}")),
                );
            }
            None => {
                self.apply_graph_event(
                    cx,
                    crate::data::Graph::default(),
                    self.graph_access_error.clone(),
                );
                self.request_expansion(cx);
            }
        }
    }

    fn apply_graph_event(
        &mut self,
        cx: &mut Cx,
        graph: crate::data::Graph,
        error: Option<String>,
    ) -> bool {
        self.table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.apply_graph(cx, graph, error))
    }

    fn handle_row_clicks(&mut self, cx: &mut Cx, actions: &Actions) {
        let mut tip = None;
        let row = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .and_then(|mut table| {
                let row = table.clicked_row(cx, actions);
                tip = table.take_tip();
                row
            });
        if let Some(request) = tip {
            self.apply_tip(cx, request);
        }
        if let Some(row) = row {
            self.request_selection(cx, row);
        }
    }

    /// Shows or hides the one shared hover tip.
    pub(crate) fn apply_tip(&mut self, cx: &mut Cx, request: TipRequest) {
        if let Some(mut tip) = self
            .ui
            .widget(cx, ids!(hover_tip))
            .borrow_mut::<CalloutTooltip>()
        {
            match request {
                TipRequest::Show { rect, text, side } => tip.show_with_options(
                    cx,
                    &text,
                    rect,
                    CalloutTooltipOptions {
                        position: side,
                        ..CalloutTooltipOptions::default()
                    },
                ),
                TipRequest::Hide => tip.hide(cx),
            }
        }
    }
}
