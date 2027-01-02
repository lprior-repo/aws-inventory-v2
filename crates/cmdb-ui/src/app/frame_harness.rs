use super::App;
use crate::dag::graph::DagGraph;
use crate::dag::widget::DagView;
use crate::frame_harness::{FrameHarness, report::Scene};
use makepad_widgets::{Cx, Event, LabelWidgetRefExt, LiveId, ids};
use std::time::Duration;

impl App {
    pub(super) fn apply_worker_graph_status(&mut self, cx: &mut Cx, error: Option<String>) {
        self.graph_access_error = error.clone();
        self.apply_graph_event(cx, crate::data::Graph::default(), error);
    }

    pub(super) fn select_graph_resource(&mut self, cx: &mut Cx, id: &str) {
        let row = if let Some(graph) = self.topology_graph() {
            graph.nodes.iter().find(|row| row.key == id).cloned()
        } else {
            self.table(cx)
                .borrow::<crate::table::ResourceTable>()
                .and_then(|table| table.row_for_id(id))
        };
        if self.explore_active() {
            self.explore_select(cx, id);
            return;
        }
        self.select_inventory_resource(cx, row);
    }

    fn select_inventory_resource(&mut self, cx: &mut Cx, row: Option<crate::data::Row>) {
        let Some(present_row) = row else {
            return;
        };
        let previous = self
            .table(cx)
            .borrow::<crate::table::ResourceTable>()
            .and_then(|table| table.selected_row())
            .filter(|old| old.key != present_row.key);
        let accepted = self.request_resource_selection(cx, present_row);
        if accepted && let Some(present_previous) = previous {
            self.push_map_history(present_previous);
            self.sync_view(cx);
        }
    }

    fn request_resource_selection(&mut self, cx: &mut Cx, row: crate::data::Row) -> bool {
        if self.topology_graph().is_some() {
            self.request_graph_selection(cx, row)
        } else {
            self.request_selection(cx, row)
        }
    }

    pub(super) fn start_frame_harness(&mut self, cx: &mut Cx) {
        let config = self
            .worker_config
            .as_ref()
            .map_or_else(crate::cli::startup_config, Clone::clone);
        let Some(present_config) = config.frame_harness else {
            return;
        };
        match FrameHarness::new(cx, present_config) {
            Ok(harness) => {
                self.frame_harness = Some(harness);
                self.set_view_mode(cx, super::ViewMode::Graph);
            }
            Err(error) => {
                crate::output::stderr(format_args!("frame_harness unavailable: {error}\n"));
                cx.quit();
            }
        }
    }

    pub(super) fn apply_harness_graph(
        &mut self,
        cx: &mut Cx,
        graph: DagGraph,
        resources: u64,
        edges: u64,
    ) {
        let dag_ref = self.ui.widget(cx, ids!(dag));
        if let Some(mut dag) = dag_ref.borrow_mut::<DagView>() {
            dag.set_dag(cx, graph);
            drop(dag);
            self.mark_harness_ready(cx, resources, edges);
        } else if let Some(harness) = self.frame_harness.as_mut() {
            harness.abort(cx, "DagView is unavailable".to_owned());
        }
    }

    fn mark_harness_ready(&mut self, cx: &mut Cx, resources: u64, edges: u64) {
        if let Some(harness) = self.frame_harness.as_mut() {
            harness.resources = resources;
            harness.source_edges = edges;
            harness.ready = true;
            self.ui.label(cx, ids!(graph_counts)).set_text(
                cx,
                &format!("Frame harness · {resources} input resources · current painter cap 2000"),
            );
        }
    }

    pub(super) fn step_frame_harness(&mut self, cx: &mut Cx, event: &Event) {
        let Some(harness) = self.frame_harness.as_mut() else {
            return;
        };
        let Some(state) = harness.before_event(cx, event) else {
            return;
        };
        let dag_ref = self.ui.widget(cx, ids!(dag));
        if let Some(mut dag) = dag_ref.borrow_mut::<DagView>() {
            dag.harness_path(cx, state);
            for click in harness.clicks..state.clicks {
                harness.successful_clicks = harness
                    .successful_clicks
                    .saturating_add(u8::from(dag.harness_click(cx, click)));
            }
            harness.clicks = state.clicks;
        }
    }

    pub(super) fn finish_harness_event(&mut self, cx: &mut Cx, event: &Event, dispatch: Duration) {
        let Some(harness) = self.frame_harness.as_mut() else {
            return;
        };
        let dag_ref = self.ui.widget(cx, ids!(dag));
        let Some(dag) = dag_ref.borrow::<DagView>() else {
            return;
        };
        if dag.harness_drawn() {
            let scene = if matches!(event, Event::Draw(_)) {
                dag.harness_scene()
            } else {
                Scene::default()
            };
            harness.after_event(cx, event, dispatch, scene);
        }
    }

    pub(super) fn shutdown_frame_harness(&mut self, cx: &mut Cx) {
        if let Some(harness) = self.frame_harness.as_mut() {
            harness.finish(cx);
        }
    }
}
