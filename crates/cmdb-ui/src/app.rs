#[cfg(test)]
use makepad_widgets::{
    Animate, AppMain, ButtonAction, CheckBoxAction, CheckBoxWidgetRefExt, Cx2d, DrawEvent,
    DrawList2d, DrawListExt, DrawPass, KeyCode, KeyEvent, KeyModifiers, LabelWidgetRefExt, Layout,
    MenuAction, MenuLayerWidgetRefExt, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    TextInputAction, TextInputWidgetRefExt, TimerEvent, Vec2d, Vec4f, WidgetActionCxExt, WindowId,
    WindowWidgetRefExt, dvec2, live_id,
};
#[path = "app/actions.rs"]
mod actions;
#[path = "app/command_palette.rs"]
mod command_palette;
mod cost;
mod cost_runners;
mod drill;
#[path = "app/exploration.rs"]
mod exploration;
#[path = "app/frame_harness.rs"]
mod frame_harness;
mod navigation;
mod ontology;
#[cfg(test)]
mod paging_tests;
#[path = "app/requests.rs"]
mod requests;
#[path = "app/sql_action.rs"]
mod sql_action;
mod question_library;
mod tag_map;
mod tag_schema;
#[path = "app/workspace.rs"]
mod workspace;
use actions::{dim_tab, highlight_tab};
use makepad_widgets::makepad_platform::thread::SignalToUI;
use makepad_widgets::{
    Actions, Apply, Area, ButtonWidgetRefExt, CalloutTooltip, CalloutTooltipOptions, Cx, Event,
    LiveId, NextFrame, Scope, Script, ScriptApply, ScriptDeriveMarker, ScriptHook, ScriptMod,
    ScriptNew, ScriptObject, ScriptTypeId, ScriptTypeProps, ScriptValue, ScriptVm, Timer,
    ViewWidgetRefExt, WidgetRef, ids, script_apply_eval, script_eval, script_proto_build_c,
    script_proto_inner, script_type_check_c, vec4,
};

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
    Tags,
    Cost,
    Ontology,
    Questions,
}

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
    #[rust]
    view_mode: ViewMode,
    #[rust]
    navigation: navigation::History,
    #[rust]
    estate_sample: bool,
    #[rust]
    estate_view: crate::dag::estate::views::EstateView,
    #[rust]
    tag_mode: bool,
    #[rust]
    tag_query: String,
    #[rust]
    tag_key: String,
    #[rust]
    tag_projection: tag_map::Cache,
    #[rust]
    drill_gesture: drill::Gesture,
    #[rust]
    resource_menu: Option<drill::ResourceMenu>,
    #[rust]
    inventory_return_key: Option<String>,
    #[rust]
    window_width: f64,
    #[rust]
    window_height: f64,
    #[rust]
    workspace_chrome_state: Option<(ViewMode, bool, bool, bool)>,
    #[rust]
    compact_layout: bool,
    #[rust]
    compact_inspector_open: bool,
    #[rust]
    map_focus: bool,
    #[rust]
    explore_panel_pref: Option<bool>,
    #[rust]
    explore_find_query: String,
    #[rust]
    explore_find_at: Option<usize>,
    #[rust]
    explore_ticket: u64,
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
    #[rust]
    palette_facet: Option<crate::data::Facet>,
    #[rust]
    palette_query: String,
    #[rust]
    palette_items: Vec<crate::palette::PaletteItem>,
    #[rust]
    palette_cursor: usize,
    #[rust]
    palette_fade_snaps: bool,
    #[rust]
    focus_palette_attempts: u8,
    #[rust]
    explore: crate::explore::ExploreGraph,
    #[rust]
    explore_pending: crate::explore::pending::Pendings,
    #[rust]
    explore_outbox: crate::explore::pending::Outbox<exploration::Load>,
    #[rust]
    explore_stack: Option<String>,
    #[rust]
    explore_seed: Option<crate::explore::Hood>,
    #[rust]
    explore_seed_rows: std::collections::BTreeMap<String, crate::data::Row>,
    #[rust]
    explore_rows: std::collections::BTreeMap<String, crate::data::Row>,
    #[rust]
    explore_reframe: bool,
    #[rust]
    estate_reload_pending: bool,
    #[rust]
    explore_failed: Option<crate::data::Row>,
    #[rust]
    expansion_error: Option<exploration::ExpansionError>,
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
            self.remember_location(cx);
        }
        self.show_mode(cx, mode);
    }

    fn show_mode(&mut self, cx: &mut Cx, mode: ViewMode) {
        if self.sql_action.is_open() {
            self.sql_action.toggle(cx, &self.ui);
        }
        if self.view_mode == mode {
            return;
        }
        self.transition_to_mode(cx, mode);
    }

    fn transition_to_mode(&mut self, cx: &mut Cx, mode: ViewMode) {
        self.prepare_mode_change(cx);
        self.view_mode = mode;
        if mode == ViewMode::Table {
            self.restore_inventory_selection(cx);
        } else if matches!(
            mode,
            ViewMode::Tags | ViewMode::Overview | ViewMode::Ontology
        ) {
            self.ensure_summary_class(cx);
        }
        self.sync_view(cx);
        self.activate_workspace(cx);
        if !self.reduced_motion {
            self.scene_started = None;
            self.paint_scene_accent(cx, 1.0);
            self.scene_frame = cx.new_next_frame();
        }
    }

    fn prepare_mode_change(&mut self, cx: &mut Cx) {
        if self.view_mode == ViewMode::Graph {
            self.map_focus = false;
        }
        cx.set_key_focus(Area::Empty);
        self.focus_search_after_draw = false;
        if self.view_mode == ViewMode::Table {
            self.inventory_return_key = self
                .table(cx)
                .borrow::<ResourceTable>()
                .and_then(|table| table.selected_key());
        }
        self.drill_gesture = drill::Gesture::default();
    }

    // Never summarize the combined diagnostic list or a category the
    // snapshot doesn't contain. Keep other filters; Back restores the list.
    fn ensure_summary_class(&mut self, cx: &mut Cx) {
        use crate::data::RecordClass;
        let mut filter = {
            let widget = self.table(cx);
            let Some(table) = widget.borrow::<ResourceTable>() else {
                return;
            };
            let class = table.record_class();
            let needs_resources = match self.view_mode {
                ViewMode::Tags | ViewMode::Ontology => !class.is_deployment_scope(),
                ViewMode::Overview => {
                    class == RecordClass::All
                        || (class == RecordClass::Unknown
                            && table.estate_loaded()
                            && table.estate().unclassified == 0
                            && (table.estate_error().is_none()
                                || !table.estate().records.is_empty()))
                }
                ViewMode::Table
                | ViewMode::Graph
                | ViewMode::Estate
                | ViewMode::Fleet
                | ViewMode::Investigation
                | ViewMode::Saved
                | ViewMode::Cost
                | ViewMode::Questions => false,
            };
            if !needs_resources {
                return;
            }
            table.filter()
        };
        filter.class = RecordClass::Deployed;
        self.request_filter(cx, filter);
    }

    fn restore_inventory_selection(&mut self, cx: &mut Cx) {
        let previous = self.inventory_return_key.take();
        let changed = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.reconcile_selection(previous.as_deref()));
        if changed {
            self.investigation_override = None;
            self.selection_changed_automatically(cx);
            crate::chrome::sync_chrome(&self.ui, cx, self.expanded_tags.as_deref());
        }
    }

    fn paint_scene_accent(&self, cx: &mut Cx, emphasis: f64) {
        let mut line = self.ui.view(cx, ids!(scene_motion));
        let inner_emphasis = crate::dag::view::f32_of(emphasis);
        let color = vec4(
            0.14 + 0.25 * inner_emphasis,
            0.19 + 0.59 * inner_emphasis,
            0.27 + 0.73 * inner_emphasis,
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
        self.sync_back(cx);
        self.sync_workspace(cx);
        let graph = self.view_mode == ViewMode::Graph;
        self.sync_panes(cx);
        if graph {
            self.sync_graph_view(cx);
        }
        let graph_flag = usize::from(graph);
        script_eval!(cx, { mod.state.graph_view = #(graph_flag) });
    }

    fn sync_graph_view(&mut self, cx: &mut Cx) {
        let drawn = self.explore_drawn();
        let reframe = std::mem::take(&mut self.explore_reframe);
        let keep_camera = !reframe;
        let source = self.graph_source();
        let overlay = self.graph_overlay();
        let explored = match (&drawn, overlay.is_none()) {
            (Some((matched_graph, marks)), true) => Some(crate::graph_view::Explored {
                graph: matched_graph,
                error: self
                    .expansion_error
                    .as_ref()
                    .map(|error| error.message.as_str()),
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
        self.sync_map_back(cx);
        self.sync_topology_path(cx);
        self.sync_topology_impact(cx);
    }

    fn graph_source(&self) -> &'static str {
        match self.worker_config.as_ref() {
            Some(config) if config.portable.is_some() => "Portable offline",
            Some(config) if config.graph_url.is_some() && config.graph_name.is_some() => "FalkorDB",
            Some(config) if config.graph_url.is_some() || config.graph_name.is_some() => {
                "Graph setup"
            }
            _ => "PostgreSQL",
        }
    }

    fn graph_overlay(&self) -> Option<(&crate::data::Graph, &'static str)> {
        let portable = self
            .worker_config
            .as_ref()
            .is_some_and(|config| config.portable.is_some());
        if portable {
            return None;
        }
        let graph = self.topology_graph()?;
        let label = match (
            crate::data::deployed_only(),
            self.topology_impact.graph().is_some(),
        ) {
            (true, true) => "Estate · everything connected in either direction",
            (true, false) => "Estate · directed path evidence",
            (false, true) => "PostgreSQL · incoming reachability evidence",
            (false, false) => "PostgreSQL · directed path evidence",
        };
        Some((graph, label))
    }

    fn sync_map_back(&self, cx: &mut Cx) {
        let back = self.ui.button(cx, ids!(map_back));
        back.set_enabled(cx, self.topology_graph().is_none());
        back.set_text(
            cx,
            if self.map_history.is_empty() {
                "Inventory"
            } else {
                "Back"
            },
        );
    }

    fn reset_filters(&mut self, cx: &mut Cx) {
        let filter = if matches!(self.view_mode, ViewMode::Tags | ViewMode::Overview) {
            Filter::default()
        } else {
            Filter::initial()
        };
        self.sync_filter_inputs(cx, &filter);
        self.request_filter(cx, filter);
        self.set_changed_within(cx, ChangedWithin::Any);
    }

    fn set_changed_within(&mut self, cx: &mut Cx, window: ChangedWithin) {
        let changed = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| {
                let before = table.selected_key();
                table.set_changed_within(cx, window);
                table.can_drill() && before != table.selected_key()
            });
        if changed {
            self.selection_changed_automatically(cx);
        }
        self.refresh(cx);
    }

    fn selection_changed_automatically(&mut self, cx: &mut Cx) {
        self.reset_copy_feedback(cx);
        if matches!(self.view_mode, ViewMode::Investigation | ViewMode::Saved) {
            self.activate_workspace(cx);
        }
        let Some(worker) = &self.worker else {
            return;
        };
        if let Err(error) = worker.invalidate_graph().map_err(String::from) {
            if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                table.graph_request_failed(cx, error);
            }
            return;
        }
        if !(self.explore_active()
            || (self.view_mode == ViewMode::Graph && self.topology_graph().is_some()))
        {
            self.request_expansion(cx);
        }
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
            } => self.apply_snapshot(cx, (counts, rows, total, has_more), error),
            WorkerEvent::PortableRejected {
                error,
                preserve_view,
            } => {
                self.retry_worker = true;
                if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                    table.apply_portable_error(cx, error.clone(), preserve_view);
                }
                self.sync_inventory_panels(cx);
                if !preserve_view {
                    self.clear_rejected_snapshot(cx, error);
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
                return self.apply_page_more(cx, filter, rows, (has_more, error));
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
                self.apply_estate_event(cx, estate, error);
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
            WorkerEvent::Waste { report } => {
                self.apply_cost_report(cx, report);
                return;
            }
            WorkerEvent::LibraryQuestion { result } => {
                match result {
                    crate::question_library::model::LibraryResult::Ok(entry) => {
                        self.apply_question_entry(cx, *entry)
                    }
                    crate::question_library::model::LibraryResult::Err(error) => {
                        self.apply_question_error(cx, *error.entry)
                    }
                }
                return;
            }
        }
        self.refresh(cx);
    }

    fn clear_rejected_snapshot(&mut self, cx: &mut Cx, error: String) {
        self.fail_deployed_snapshot(cx, &error);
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

    fn apply_page_more(
        &mut self,
        cx: &mut Cx,
        filter: Filter,
        rows: Vec<crate::data::Row>,
        page: (bool, Option<String>),
    ) {
        let (has_more, error) = page;
        let succeeded = error.is_none();
        let complete = succeeded && !has_more;
        let Some(selection_changed) =
            self.table(cx)
                .borrow_mut::<ResourceTable>()
                .and_then(|mut table| {
                    let before = table.selected_key();
                    table
                        .apply_more(cx, &filter, rows, has_more, error)
                        .then(|| before != table.selected_key())
                })
        else {
            return;
        };
        self.sync_inventory_panels(cx);
        if succeeded {
            self.request_more(cx);
        }
        if complete {
            self.start_pending_ontology(cx);
        }
        self.restore_location_selection(cx, !has_more || !succeeded);
        if selection_changed {
            self.selection_changed_automatically(cx);
            self.refresh(cx);
        } else {
            crate::chrome::sync_chrome(&self.ui, cx, self.expanded_tags.as_deref());
        }
    }

    fn apply_estate_event(
        &mut self,
        cx: &mut Cx,
        mut estate: crate::data::Estate,
        error: Option<String>,
    ) {
        // The projected graph can contain all records or only a subset. Capture
        // the classification totals before dropping raw records in restricted mode.
        let totals =
            crate::overview::model::DeploymentTotals::from_estate(&estate, error.is_some());
        if crate::data::deployed_only() {
            self.invalidate_topology_scope();
            self.replace_explorer_scope(cx, &estate.nodes, error.is_none());
            self.topology_worker
                .set_deployments(error.is_none().then_some(&estate));
            estate.records = Default::default();
            estate.excluded = 0;
            estate.unclassified = 0;
        }
        if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
            if crate::data::deployed_only()
                && let Some(mut ops) = self
                    .ui
                    .widget(cx, ids!(ops_panel))
                    .borrow_mut::<crate::operations::OperationsPanel>()
            {
                ops.set_deployed(cx, &estate, error.is_some());
            }
            table.apply_estate(cx, estate, error);
            if let Some(mut overview) = self
                .ui
                .widget(cx, ids!(overview_panel))
                .borrow_mut::<crate::overview::OverviewPanel>()
            {
                overview.set_deployments(cx, totals, &table);
            }
        }
        self.tag_projection = Default::default();
        // Classification can finish after navigation, or change on refresh.
        if self.view_mode == ViewMode::Overview && totals.is_some_and(|t| t.unclassified == 0) {
            self.ensure_summary_class(cx);
        }
        self.sync_inventory_panels(cx);
        if self.ontology.requested {
            if crate::data::deployed_only() || self.view_mode == ViewMode::Ontology {
                self.start_ontology_pass(cx);
            } else {
                // A new classification replaces the one behind the cached type map.
                self.ontology.requested = false;
                self.ontology.refresh_pending = false;
                self.ontology.model = None;
                self.ontology.details.clear();
                self.ontology.directory = None;
                self.ontology.samples.clear();
                self.ontology.prune_selection();
            }
        }
        if self.view_mode == ViewMode::Estate {
            self.sync_estate_map(cx);
        } else if self.view_mode == ViewMode::Graph && crate::data::deployed_only() {
            self.sync_view(cx);
        }
        crate::chrome::sync_chrome(&self.ui, cx, self.expanded_tags.as_deref());
    }

    fn fail_deployed_snapshot(&mut self, cx: &mut Cx, error: &str) {
        if crate::data::deployed_only() {
            self.estate_reload_pending = false;
            self.topology_worker.set_deployment_count(None);
            self.apply_estate_event(cx, Default::default(), Some(error.to_owned()));
        }
    }

    fn invalidate_topology_scope(&mut self) {
        self.topology_path.clear();
        self.topology_impact.clear();
        self.comparison_path_queued = false;
    }

    fn apply_snapshot(
        &mut self,
        cx: &mut Cx,
        snapshot: (crate::data::Counts, Vec<crate::data::Row>, u64, bool),
        error: Option<String>,
    ) {
        let (counts, rows, total, has_more) = snapshot;
        let complete = error.is_none() && !has_more;
        let finished = !has_more || error.is_some();
        self.retry_worker = error.is_some();
        if crate::data::deployed_only() {
            self.topology_worker
                .set_deployment_count(error.is_none().then_some(counts.resources));
        }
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
        self.sync_inventory_panels(cx);
        self.apply_snapshot_graph(cx, error);
        self.finish_snapshot(cx, complete, finished);
    }

    fn apply_snapshot_graph(&mut self, cx: &mut Cx, error: Option<String>) {
        match error {
            Some(present_error) => {
                self.fail_deployed_snapshot(cx, &present_error);
                self.apply_graph_event(
                    cx,
                    crate::data::Graph::default(),
                    Some(format!("database unavailable · {present_error}")),
                );
            }
            None => {
                self.apply_graph_event(
                    cx,
                    crate::data::Graph::default(),
                    self.graph_access_error.clone(),
                );
                self.refresh_explorer(cx);
                self.request_expansion(cx);
            }
        }
    }

    fn finish_snapshot(&mut self, cx: &mut Cx, complete: bool, finished: bool) {
        self.restore_location_selection(cx, finished);
        self.request_more(cx);
        if complete {
            self.start_pending_ontology(cx);
        }
    }

    fn scope_graph(&self, cx: &mut Cx, graph: &mut crate::data::Graph) {
        if !crate::data::deployed_only() {
            return;
        }
        if graph.nodes.is_empty() && graph.tag_root.is_none() {
            graph.edges.clear();
            graph.group_totals.clear();
            return;
        }
        let widget = self.table(cx);
        let Some(table) = widget.borrow::<ResourceTable>() else {
            *graph = Default::default();
            return;
        };
        let keys: std::collections::HashMap<_, _> =
            table.estate().nodes.iter().map(|n| (&n.key, n)).collect();
        if !Self::scope_existing_graph(graph, &keys) {
            return;
        }
        Self::scope_estate_edges(graph, table.estate().edges.as_slice(), &keys);
        Self::scope_group_totals(graph, &keys);
        graph.group_totals_partial =
            table.estate().edges_truncated || table.estate_error().is_some();
    }

    fn scope_existing_graph(
        graph: &mut crate::data::Graph,
        keys: &std::collections::HashMap<&String, &crate::data::Row>,
    ) -> bool {
        graph.nodes.retain_mut(|n| {
            if let Some(row) = keys.get(&n.key) {
                n.tags.clone_from(&row.tags);
                true
            } else {
                false
            }
        });
        graph
            .edges
            .retain(|e| keys.contains_key(&e.from) && keys.contains_key(&e.to));
        graph.group_totals.clear();
        let Some(root) = graph
            .tag_root
            .clone()
            .or_else(|| graph.nodes.first().map(|n| n.key.clone()))
        else {
            return false;
        };
        keys.contains_key(&root)
    }

    fn push_scoped_node(
        graph: &mut crate::data::Graph,
        keys: &std::collections::HashMap<&String, &crate::data::Row>,
        seen: &mut std::collections::HashSet<String>,
        key: &String,
    ) {
        if let Some(n) = keys.get(key)
            && seen.insert(key.clone())
        {
            graph.nodes.push((**n).clone());
        }
    }

    fn scope_estate_edges(
        graph: &mut crate::data::Graph,
        edges: &[crate::data::Edge],
        keys: &std::collections::HashMap<&String, &crate::data::Row>,
    ) {
        let Some(root) = graph
            .tag_root
            .clone()
            .or_else(|| graph.nodes.first().map(|n| n.key.clone()))
        else {
            return;
        };
        let mut seen: std::collections::HashSet<_> =
            graph.nodes.iter().map(|n| n.key.clone()).collect();
        let mut relations: std::collections::HashSet<_> = graph
            .edges
            .iter()
            .map(|e| (e.from.clone(), e.to.clone(), e.label.clone()))
            .collect();
        for e in edges {
            if e.from != root && e.to != root {
                continue;
            }
            if !relations.insert((e.from.clone(), e.to.clone(), e.label.clone())) {
                continue;
            }
            for key in [&e.from, &e.to] {
                Self::push_scoped_node(graph, keys, &mut seen, key);
            }
            graph.edges.push(e.clone());
        }
    }

    fn add_group_total(
        totals: &mut std::collections::BTreeMap<(String, bool, String), usize>,
        keys: &std::collections::HashMap<&String, &crate::data::Row>,
        e: &crate::data::Edge,
        outgoing: bool,
        other_key: &String,
    ) {
        if let Some(other) = keys.get(other_key) {
            let total = totals
                .entry((e.label.clone(), outgoing, other.kind.clone()))
                .or_insert(0_usize);
            *total = total.saturating_add(1);
        }
    }

    fn scope_group_totals(
        graph: &mut crate::data::Graph,
        keys: &std::collections::HashMap<&String, &crate::data::Row>,
    ) {
        let Some(root) = graph
            .tag_root
            .clone()
            .or_else(|| graph.nodes.first().map(|n| n.key.clone()))
        else {
            return;
        };
        let mut totals = std::collections::BTreeMap::new();
        for e in &graph.edges {
            Self::accumulate_group_total(&mut totals, keys, &root, e);
        }
        graph.group_totals = totals
            .into_iter()
            .map(
                |((relation, outgoing, kind), total)| crate::data::GroupTotal {
                    relation,
                    outgoing,
                    kind,
                    total,
                },
            )
            .collect();
    }

    fn accumulate_group_total(
        totals: &mut std::collections::BTreeMap<(String, bool, String), usize>,
        keys: &std::collections::HashMap<&String, &crate::data::Row>,
        root: &str,
        edge: &crate::data::Edge,
    ) {
        let outgoing = edge.from == root;
        if !outgoing && edge.to != root {
            return;
        }
        let other_key = if outgoing { &edge.to } else { &edge.from };
        Self::add_group_total(totals, keys, edge, outgoing, other_key);
    }

    fn apply_graph_event(
        &mut self,
        cx: &mut Cx,
        mut graph: crate::data::Graph,
        error: Option<String>,
    ) -> bool {
        self.scope_graph(cx, &mut graph);
        self.apply_scoped_graph(cx, graph, error)
    }

    fn apply_scoped_graph(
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
        if let Some(present_row) = row {
            self.request_selection(cx, present_row);
        }
    }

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
