//! The explorer in the Relationships view. It holds the accumulated graph: a
//! resource's neighbourhood is seeded when Relationships opens, and each expand
//! merges the loader's answer in place. Plain clicks only select; the controls,
//! double-click and Enter map onto the explorer's own operations here.

use super::*;
use crate::dag::widget::{DagEdgeAction, DagView};
use crate::data::{Graph, Row};
use crate::explore::canvas::{self, Marks, NodeAction, Totals};
use crate::explore::panel::{self, LEGEND_ROWS, NEIGHBOUR_ROWS};
use crate::explore::pending::Purpose;
use crate::explore::{ExploreGraph, Hood, LegendRow, NeighbourRow, PageRequest, source_words};

/// Trail crumbs the bar shows, most recent last.
const CRUMBS: usize = 8;
/// Characters a crumb keeps before it is cut with an ellipsis.
const CRUMB_CHARS: usize = 18;
/// Most selections the Back history keeps.
const HISTORY_CAP: usize = 32;

/// Window width from which the explorer panel opens by default.
const EXPLORE_PANEL_BREAKPOINT: f64 = 1_280.0;

const LEGEND_KIND_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_kind_0),
    ids!(legend_kind_1),
    ids!(legend_kind_2),
    ids!(legend_kind_3),
    ids!(legend_kind_4),
    ids!(legend_kind_5),
    ids!(legend_kind_6),
    ids!(legend_kind_7),
    ids!(legend_kind_8),
    ids!(legend_kind_9),
    ids!(legend_kind_10),
    ids!(legend_kind_11),
    ids!(legend_kind_12),
    ids!(legend_kind_13),
    ids!(legend_kind_14),
    ids!(legend_kind_15),
];
const LEGEND_RELATION_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_relation_0),
    ids!(legend_relation_1),
    ids!(legend_relation_2),
    ids!(legend_relation_3),
    ids!(legend_relation_4),
    ids!(legend_relation_5),
    ids!(legend_relation_6),
    ids!(legend_relation_7),
    ids!(legend_relation_8),
    ids!(legend_relation_9),
    ids!(legend_relation_10),
    ids!(legend_relation_11),
    ids!(legend_relation_12),
    ids!(legend_relation_13),
    ids!(legend_relation_14),
    ids!(legend_relation_15),
];
const NEIGHBOUR_ROW_IDS: [&[LiveId]; NEIGHBOUR_ROWS] = [
    ids!(neighbour_row_0),
    ids!(neighbour_row_1),
    ids!(neighbour_row_2),
    ids!(neighbour_row_3),
    ids!(neighbour_row_4),
    ids!(neighbour_row_5),
    ids!(neighbour_row_6),
    ids!(neighbour_row_7),
    ids!(neighbour_row_8),
    ids!(neighbour_row_9),
    ids!(neighbour_row_10),
    ids!(neighbour_row_11),
];
const NEIGHBOUR_LABEL_IDS: [&[LiveId]; NEIGHBOUR_ROWS] = [
    ids!(neighbour_label_0),
    ids!(neighbour_label_1),
    ids!(neighbour_label_2),
    ids!(neighbour_label_3),
    ids!(neighbour_label_4),
    ids!(neighbour_label_5),
    ids!(neighbour_label_6),
    ids!(neighbour_label_7),
    ids!(neighbour_label_8),
    ids!(neighbour_label_9),
    ids!(neighbour_label_10),
    ids!(neighbour_label_11),
];
const NEIGHBOUR_ADD_IDS: [&[LiveId]; NEIGHBOUR_ROWS] = [
    ids!(neighbour_add_0),
    ids!(neighbour_add_1),
    ids!(neighbour_add_2),
    ids!(neighbour_add_3),
    ids!(neighbour_add_4),
    ids!(neighbour_add_5),
    ids!(neighbour_add_6),
    ids!(neighbour_add_7),
    ids!(neighbour_add_8),
    ids!(neighbour_add_9),
    ids!(neighbour_add_10),
    ids!(neighbour_add_11),
];

const CRUMB_IDS: [&[LiveId]; CRUMBS] = [
    ids!(explore_crumb_0),
    ids!(explore_crumb_1),
    ids!(explore_crumb_2),
    ids!(explore_crumb_3),
    ids!(explore_crumb_4),
    ids!(explore_crumb_5),
    ids!(explore_crumb_6),
    ids!(explore_crumb_7),
];

/// An answer the explorer takes: what it was asked for, and the neighbourhood.
pub(super) struct ExploreAnswer {
    purpose: Purpose,
    hood: Hood,
    rows: Vec<Row>,
    root_row: Row,
}

/// One explorer load to send: the neighbourhood of `row`, or one page of a stack of it.
pub(super) struct Load {
    pub(super) row: Row,
    pub(super) page: Option<crate::worker::GroupPageRequest>,
}

impl App {
    /// Whether the explorer owns the canvas: Relationships is open, no path or
    /// impact overlay is shown, and the explorer holds a resource.
    pub(super) fn explore_active(&self) -> bool {
        self.view_mode == ViewMode::Graph
            && self.topology_graph().is_none()
            && !self.explore.is_empty()
    }

    /// The drawn graph and its marks, while the explorer owns the canvas.
    pub(super) fn explore_drawn(&self) -> Option<(Graph, Marks)> {
        self.explore_active().then(|| {
            let (graph, mut marks) = canvas::drawn(&self.explore.visible());
            marks.found = self.explore_find_matches().into_iter().collect();
            (graph, marks)
        })
    }

    /// Whether the side panel is open: the user's choice, else open from the
    /// breakpoint width up.
    pub(super) fn explore_panel_open(&self) -> bool {
        self.explore_panel_pref
            .unwrap_or(self.window_width >= EXPLORE_PANEL_BREAKPOINT)
    }

    /// Drawn resources the find box matches, in id order; empty while the box is empty.
    fn explore_find_matches(&self) -> Vec<String> {
        let query = self.explore_find_query.trim();
        if query.is_empty() {
            return Vec::new();
        }
        self.explore.find(query)
    }

    /// The edge the canvas has selected: its endpoints, relation and source.
    fn explore_edge_detail(&self, cx: &mut Cx) -> Option<(String, String, String, String)> {
        let widget = self.ui.widget(cx, ids!(dag));
        let dag = widget.borrow::<DagView>()?;
        let slot = dag.selected_edge()?;
        dag.edge_detail(slot)
    }

    /// A resource's name, or its id when the explorer has no name for it.
    fn explore_label(&self, id: &str) -> String {
        let name = self.explore.name(id);
        if name.is_empty() {
            id.to_owned()
        } else {
            name.to_owned()
        }
    }

    fn clear_explore_edge(&mut self, cx: &mut Cx) {
        let widget = self.ui.widget(cx, ids!(dag));
        if let Some(mut dag) = widget.borrow_mut::<DagView>() {
            dag.select_edge(cx, None);
        }
    }

    /// Drops the canvas and table selection; the inspector follows the table.
    fn clear_explore_selection(&mut self, cx: &mut Cx) {
        let widget = self.ui.widget(cx, ids!(dag));
        if let Some(mut dag) = widget.borrow_mut::<DagView>() {
            dag.clear_selection(cx);
        }
        if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
            table.deselect_keeping_graph(cx);
        }
    }

    /// After a legend press: the edge selection is dropped, and so is the node
    /// selection when its kind is now hidden.
    fn after_legend_toggle(&mut self, cx: &mut Cx) {
        self.clear_explore_edge(cx);
        if let Some(row) = self.selected_row(cx)
            && !self.explore.selection_shown(&row.key)
        {
            self.clear_explore_selection(cx);
        }
        self.refresh(cx);
    }

    /// The side panel's actions: toggle, legend, neighbours, find and the edge card.
    fn handle_explore_panel(&mut self, cx: &mut Cx, actions: &Actions) {
        if self
            .ui
            .button(cx, ids!(explore_panel_toggle))
            .clicked(actions)
        {
            self.explore_panel_pref = Some(!self.explore_panel_open());
            self.refresh(cx);
        }
        if self
            .ui
            .button(cx, ids!(explore_neighbours_toggle))
            .clicked(actions)
        {
            self.explore_neighbours_closed = !self.explore_neighbours_closed;
            self.refresh(cx);
        }
        if self
            .ui
            .button(cx, ids!(explore_legend_toggle))
            .clicked(actions)
        {
            self.explore_legend_closed = !self.explore_legend_closed;
            self.refresh(cx);
        }
        if !self.explore_active() {
            return;
        }
        let edge_clicked = self
            .ui
            .widget(cx, ids!(dag))
            .filter_actions(actions)
            .any(|item| item.cast::<DagEdgeAction>().slot.is_some());
        if edge_clicked {
            self.refresh(cx);
        }
        for (index, id) in LEGEND_KIND_IDS.iter().enumerate() {
            if self.ui.button(cx, id).clicked(actions)
                && let Some(row) = self.explore.legend().kinds.get(index).cloned()
            {
                self.explore.set_kind_hidden(&row.name, !row.hidden);
                self.after_legend_toggle(cx);
            }
        }
        for (index, id) in LEGEND_RELATION_IDS.iter().enumerate() {
            if self.ui.button(cx, id).clicked(actions)
                && let Some(row) = self.explore.legend().relations.get(index).cloned()
            {
                self.explore.set_relation_hidden(&row.name, !row.hidden);
                self.after_legend_toggle(cx);
            }
        }
        let selected = self.selected_row(cx);
        let rows = selected
            .as_ref()
            .map(|row| self.explore.neighbour_rows(&row.key))
            .unwrap_or_default();
        for (index, id) in NEIGHBOUR_ADD_IDS.iter().enumerate() {
            if self.ui.button(cx, id).clicked(actions)
                && let Some(stack) = rows.get(index).and_then(|row| row.stack.clone())
            {
                self.explore_unfold(cx, &stack);
            }
        }
        if self.ui.button(cx, ids!(neighbour_add_all)).clicked(actions) {
            for stack in rows.iter().filter_map(|row| row.stack.clone()) {
                if self.explore.at_limit() {
                    break;
                }
                self.explore_unfold(cx, &stack);
            }
        }
        if self.ui.button(cx, ids!(neighbour_expand)).clicked(actions)
            && let Some(row) = selected
        {
            self.explore_expand(cx, row);
        }
        if let Some(text) = self.ui.text_input(cx, ids!(explore_find)).changed(actions) {
            self.explore_find_query = text;
            self.explore_find_at = None;
            self.refresh(cx);
        }
        if self
            .ui
            .text_input(cx, ids!(explore_find))
            .returned(actions)
            .is_some()
        {
            let matches = self.explore_find_matches();
            if let Some(index) = panel::next_match(matches.len(), self.explore_find_at) {
                self.explore_find_at = Some(index);
                if let Some(id) = matches.get(index).cloned() {
                    self.clear_explore_edge(cx);
                    self.explore_select(cx, &id);
                    self.explore_centre_selected(cx);
                }
            }
        }
        if let Some((from, to, _, _)) = self.explore_edge_detail(cx) {
            if self
                .ui
                .button(cx, ids!(edge_card_explore_from))
                .clicked(actions)
            {
                self.clear_explore_edge(cx);
                self.explore_select(cx, &from);
            }
            if self
                .ui
                .button(cx, ids!(edge_card_explore_to))
                .clicked(actions)
            {
                self.clear_explore_edge(cx);
                self.explore_select(cx, &to);
            }
        }
    }

    /// Opening Relationships. A resource the explorer already holds as its root keeps
    /// its accumulated graph; any other selection re-seeds from the loader.
    pub(super) fn explore_seed_selected(&mut self, cx: &mut Cx) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        if self.explore.root() == Some(row.key.as_str()) {
            return;
        }
        self.explore = ExploreGraph::default();
        self.explore_rows.clear();
        self.explore_seed = None;
        self.explore_limit_hit = false;
        self.explore_pending.restart();
        self.explore_outbox.clear();
        self.explore_pending.request(Purpose::Seed, row.clone());
        self.explore_load(cx, Load { row, page: None });
    }

    /// Selects `row` inside the explorer. The loaded graph is kept and nothing is
    /// requested, so a plain click never reloads the canvas.
    pub(super) fn explore_select_row(&mut self, cx: &mut Cx, row: Row) -> bool {
        let changed = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.apply_explore_selection(cx, row));
        if changed {
            self.investigation_override = None;
            self.reset_copy_feedback(cx);
        }
        changed
    }

    /// A plain click on a drawn node: selects it, keeps the previous selection for
    /// Back, and puts the node on the trail.
    pub(super) fn explore_select(&mut self, cx: &mut Cx, id: &str) {
        if canvas::is_stack(id) {
            // A stack is selected by its id alone; Enter then unfolds it.
            self.explore_stack = Some(id.to_owned());
            self.refresh(cx);
            return;
        }
        self.explore_stack = None;
        let Some(row) = self.explore_rows.get(id).cloned() else {
            return;
        };
        let previous = self.selected_row(cx).filter(|old| old.key != row.key);
        if self.explore_select_row(cx, row) {
            if let Some(previous) = previous {
                if self.map_history.len() == HISTORY_CAP {
                    self.map_history.pop_front();
                }
                self.map_history.push_back(previous);
            }
            self.explore.visit(id);
        }
        self.refresh(cx);
    }

    /// Asks the loader for `row`'s neighbourhood; the answer merges in place. The
    /// node is selected too, so the inspector follows the expansion.
    pub(super) fn explore_expand(&mut self, cx: &mut Cx, row: Row) {
        let id = row.key.clone();
        self.explore_stack = None;
        self.explore_select_row(cx, row.clone());
        self.explore_pending.request(Purpose::Expand, row.clone());
        self.explore_load(cx, Load { row, page: None });
        self.explore.visit(&id);
        self.refresh(cx);
    }

    /// Double-click or Enter on a drawn node: a resource expands, a stack unfolds.
    pub(super) fn explore_open(&mut self, cx: &mut Cx, id: &str) {
        match canvas::open_action(id) {
            NodeAction::Expand(id) => {
                if let Some(row) = self.explore_rows.get(&id).cloned() {
                    self.explore_expand(cx, row);
                }
            }
            NodeAction::Unfold(id) => self.explore_unfold(cx, &id),
            NodeAction::Select(id) => self.explore_select(cx, &id),
        }
    }

    /// Takes the explorer's answer to a graph load. The load is matched by the node
    /// it was requested for and the explorer generation, never by the selection, so an
    /// expansion still lands after the user selects another node.
    pub(super) fn explore_answer(
        &mut self,
        graph: &Graph,
        successful: bool,
    ) -> Option<ExploreAnswer> {
        let root = graph.tag_root.as_deref()?;
        let pending = self.explore_pending.take(root)?;
        let empty = Graph::default();
        let source = if successful { graph } else { &empty };
        Some(ExploreAnswer {
            purpose: pending.purpose,
            hood: canvas::seed_hood(source, &pending.row),
            rows: source.nodes.clone(),
            root_row: pending.row,
        })
    }

    pub(super) fn apply_explore_answer(&mut self, answer: ExploreAnswer) {
        let ExploreAnswer {
            purpose,
            hood,
            rows,
            root_row,
        } = answer;
        match purpose {
            Purpose::Seed => {
                self.explore_rows.clear();
                self.explore.seed(&hood);
                self.explore_seed = Some(hood);
                self.explore_limit_hit = false;
                self.explore_reframe = true;
            }
            Purpose::Expand => {
                let merge = self.explore.merge(&hood);
                self.explore_limit_hit |= merge.limit_reached;
                self.explore.visit(&hood.root);
            }
            Purpose::Page(stack) => {
                self.explore.absorb_page(&stack, &hood);
                self.explore.unfold(&stack);
                self.explore_limit_hit |= self.explore.at_limit();
            }
        }
        for row in std::iter::once(root_row).chain(rows) {
            self.explore_rows.insert(row.key.clone(), row);
        }
        self.prune_explore_rows();
    }

    /// Collapses an expanded node; the resources only it introduced leave too.
    pub(super) fn explore_collapse(&mut self, cx: &mut Cx, id: &str) {
        self.explore.collapse(id);
        self.prune_explore_rows();
        self.deselect_if_gone(cx);
        self.refresh(cx);
    }

    pub(super) fn explore_pin(&mut self, cx: &mut Cx, id: &str) {
        self.explore.toggle_pin(id);
        self.refresh(cx);
    }

    /// Brings the next members out of a folded stack. When memory is exhausted and the
    /// store has more, the next page is requested; it unfolds when it lands.
    pub(super) fn explore_unfold(&mut self, cx: &mut Cx, id: &str) {
        let moved = self.explore.unfold(id);
        self.explore_limit_hit |= self.explore.at_limit();
        if moved == 0
            && let Some(request) = self.explore.next_page(id)
        {
            self.request_explore_page(cx, id, request);
        }
        self.refresh(cx);
    }

    /// Asks for one page of a stack: the explorer's pending entry is the stack's, so the
    /// answer joins that stack.
    fn request_explore_page(&mut self, cx: &mut Cx, stack: &str, request: PageRequest) {
        let Some(row) = self.explore_rows.get(&request.root).cloned() else {
            return;
        };
        let page = crate::worker::GroupPageRequest {
            relation: request.relation,
            outgoing: request.outgoing,
            kind: request.kind,
            offset: request.offset,
            limit: request.limit,
        };
        self.explore_pending
            .request(Purpose::Page(stack.to_owned()), row.clone());
        self.explore_load(
            cx,
            Load {
                row,
                page: Some(page),
            },
        );
    }

    /// Sends a load now, or queues it behind the load in flight.
    pub(super) fn explore_load(&mut self, cx: &mut Cx, load: Load) {
        if let Some(next) = self.explore_outbox.offer(load) {
            self.send_explore_loads(cx, next);
        }
    }

    /// Called when an explorer answer arrives: releases the next queued load.
    pub(super) fn explore_settled(&mut self, cx: &mut Cx) {
        if let Some(next) = self.explore_outbox.settled() {
            self.send_explore_loads(cx, next);
        }
    }

    /// Sends `first`; a load that cannot be sent is dropped with a visible error and the
    /// next queued load is tried, so the outbox never stalls on a failed send.
    fn send_explore_loads(&mut self, cx: &mut Cx, first: Load) {
        let mut next = Some(first);
        while let Some(load) = next.take() {
            let key = load.row.key.clone();
            let sent = match &load.page {
                Some(group) => self.send_explore_page(&load.row, group.clone()),
                None => self.enqueue_expansion(&load.row, true),
            };
            match sent {
                Ok(()) => break,
                Err(error) => {
                    self.explore_pending.cancel(&key);
                    if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                        table.graph_request_failed(cx, error);
                    }
                    next = self.explore_outbox.settled();
                }
            }
        }
    }

    fn send_explore_page(
        &self,
        row: &crate::data::Row,
        group: crate::worker::GroupPageRequest,
    ) -> Result<(), String> {
        let node = inventory_read::model::GraphNode {
            account: row.account.clone(),
            region: row.region.clone(),
            kind: row.kind.clone(),
            id: row.id.clone(),
        };
        self.worker.as_ref().map_or_else(
            || Err("inventory worker is not running".to_owned()),
            |worker| worker.page(node, group),
        )
    }

    /// Back to the seed alone: the explorer returns to its first answer.
    pub(super) fn explore_reset(&mut self, cx: &mut Cx) {
        let Some(seed) = self.explore_seed.clone() else {
            return;
        };
        self.explore_pending.restart();
        self.explore_outbox.clear();
        self.explore_stack = None;
        self.explore.seed(&seed);
        self.explore_limit_hit = false;
        self.explore_reframe = true;
        self.prune_explore_rows();
        if let Some(row) = self.explore_rows.get(&seed.root).cloned() {
            self.explore_select_row(cx, row);
        }
        self.refresh(cx);
    }

    /// The trail entries the bar shows: the most recent `CRUMBS`, oldest first.
    fn crumb_window(&self) -> Vec<String> {
        let trail = self.explore.trail();
        let start = trail.len().saturating_sub(CRUMBS);
        trail.iter().skip(start).cloned().collect()
    }

    /// A trail crumb selects its node and centres the canvas on it.
    pub(super) fn explore_crumb(&mut self, cx: &mut Cx, index: usize) {
        let window = self.crumb_window();
        if let Some(id) = window.get(index).cloned() {
            self.explore_select(cx, &id);
            self.explore_centre_selected(cx);
        }
    }

    /// Centres the canvas on the selected node, keeping its zoom.
    /// Frames the explorer's root with its relationships when a new graph is seeded.
    pub(super) fn focus_explore_root(&mut self, cx: &mut Cx) {
        let Some(root) = self.explore.root().map(str::to_owned) else {
            return;
        };
        let widget = self.ui.widget(cx, ids!(dag));
        if let Some(mut dag) = widget.borrow_mut::<DagView>() {
            dag.focus_id(cx, &root);
        }
    }

    pub(super) fn explore_centre_selected(&mut self, cx: &mut Cx) {
        if !self.explore_active() {
            return;
        }
        let Some(id) = self.selected_row(cx).map(|row| row.key) else {
            return;
        };
        let widget = self.ui.widget(cx, ids!(dag));
        if let Some(mut dag) = widget.borrow_mut::<DagView>() {
            dag.centre_id(cx, &id);
        }
    }

    fn prune_explore_rows(&mut self) {
        let explore = &self.explore;
        self.explore_rows.retain(|key, _| explore.contains(key));
    }

    fn deselect_if_gone(&mut self, cx: &mut Cx) {
        let Some(selected) = self.selected_row(cx) else {
            return;
        };
        if !self.explore.contains(&selected.key)
            && let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>()
        {
            table.deselect_keeping_graph(cx);
        }
    }

    /// The node the canvas has selected, when the explorer owns the canvas.
    pub(super) fn explore_selected_id(&self, cx: &mut Cx) -> Option<String> {
        if !self.explore_active() {
            return None;
        }
        let widget = self.ui.widget(cx, ids!(dag));
        let dag = widget.borrow::<DagView>()?;
        dag.selected_id().map(str::to_owned)
    }

    /// Button, trail and keyboard actions for the explorer.
    pub(super) fn handle_explore_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if let Some(id) = crate::graph_view::open_id(&self.ui, cx, actions)
            && self.explore_active()
        {
            self.explore_open(cx, &id);
        }
        self.handle_explore_panel(cx, actions);
        if !self.explore_active() {
            return;
        }
        let selected = self.selected_row(cx);
        if self.ui.button(cx, ids!(explore_expand)).clicked(actions)
            && let Some(row) = selected.clone()
        {
            self.explore_expand(cx, row);
        }
        if self.ui.button(cx, ids!(explore_collapse)).clicked(actions)
            && let Some(row) = selected.clone()
        {
            self.explore_collapse(cx, &row.key);
        }
        if self.ui.button(cx, ids!(explore_pin)).clicked(actions)
            && let Some(row) = selected
        {
            self.explore_pin(cx, &row.key);
        }
        if self.ui.button(cx, ids!(explore_reset)).clicked(actions) {
            self.explore_reset(cx);
        }
        for (index, id) in CRUMB_IDS.iter().enumerate() {
            if self.ui.button(cx, id).clicked(actions) {
                self.explore_crumb(cx, index);
            }
        }
    }

    /// Writes the explorer's status line, pin label and trail bar.
    pub(super) fn sync_explore_controls(&mut self, cx: &mut Cx, marks: Option<&Marks>) {
        let status = if self.explore.is_empty() {
            String::new()
        } else {
            let totals: Totals = canvas::totals(&self.explore);
            let limit = self.explore_limit_hit || self.explore.node_count() >= canvas::NODE_LIMIT;
            canvas::status_text(totals, self.explore.any_truncated(), limit)
        };
        self.ui
            .label(cx, ids!(explore_status))
            .set_text(cx, &status);
        let selected = self.selected_row(cx).map(|row| row.key);
        let pinned = match (marks, selected.as_deref()) {
            (Some(marks), Some(key)) => marks.pinned.contains(key),
            _ => false,
        };
        self.ui
            .button(cx, ids!(explore_pin))
            .set_text(cx, if pinned { "Unpin" } else { "Pin" });
        let window = self.crumb_window();
        for (index, id) in CRUMB_IDS.iter().enumerate() {
            let button = self.ui.button(cx, id);
            match window.get(index) {
                Some(entry) => {
                    let name = self.explore.name(entry);
                    let label = if name.is_empty() {
                        entry.as_str()
                    } else {
                        name
                    };
                    button.set_text(cx, &canvas::crumb_text(label, CRUMB_CHARS));
                    button.set_visible(cx, true);
                }
                None => button.set_visible(cx, false),
            }
        }
        let more = self.explore.trail().len() > CRUMBS;
        self.ui
            .label(cx, ids!(explore_trail_more))
            .set_visible(cx, more);
        self.sync_explore_panel(cx, marks);
    }

    /// Fills the side panel: neighbour rows, legend rows, the edge card and the find
    /// count. The panel itself shows only while the explorer owns the canvas.
    fn sync_explore_panel(&mut self, cx: &mut Cx, marks: Option<&Marks>) {
        let active = self.explore_active();
        let shown = active && self.explore_panel_open() && !self.map_focus && !self.compact_layout;
        self.ui
            .widget(cx, ids!(explore_panel))
            .set_visible(cx, shown);
        if !active {
            return;
        }
        let selected = self.selected_row(cx).map(|row| row.key);
        let expanded = match (marks, selected.as_deref()) {
            (Some(marks), Some(key)) => marks.expanded.contains(key),
            _ => false,
        };
        let rows: Vec<NeighbourRow> = selected
            .as_deref()
            .map(|key| self.explore.neighbour_rows(key))
            .unwrap_or_default();
        let note = match (selected.is_some(), expanded, rows.is_empty()) {
            (false, _, _) => "Select a resource to list its neighbours.".to_owned(),
            (true, false, _) => "Not expanded yet. Expand it to load its neighbours.".to_owned(),
            (true, true, true) => "No neighbours are loaded for this resource.".to_owned(),
            (true, true, false) => format!("{} groups around this resource.", rows.len()),
        };
        self.ui.label(cx, ids!(neighbour_note)).set_text(cx, &note);
        self.ui
            .widget(cx, ids!(explore_neighbours))
            .set_visible(cx, !self.explore_neighbours_closed);
        self.ui
            .widget(cx, ids!(explore_legend))
            .set_visible(cx, !self.explore_legend_closed);
        self.ui
            .button(cx, ids!(neighbour_expand))
            .set_visible(cx, selected.is_some() && !expanded);
        self.ui
            .button(cx, ids!(neighbour_add_all))
            .set_visible(cx, !rows.is_empty());
        for (index, row_id) in NEIGHBOUR_ROW_IDS.iter().enumerate() {
            let row = rows.get(index);
            self.ui.widget(cx, row_id).set_visible(cx, row.is_some());
            if let Some(row) = row {
                let partial = if row.partial { "+" } else { "" };
                let text = format!(
                    "{} {} · {}   {} of {}{partial}",
                    row.arrow(),
                    row.relation,
                    panel::kind_label(&row.kind),
                    row.shown,
                    row.total
                );
                self.ui
                    .label(cx, NEIGHBOUR_LABEL_IDS.get(index).copied().unwrap_or(&[]))
                    .set_text(cx, &text);
                let add = if row.stack.is_some() {
                    "Add"
                } else {
                    "All shown"
                };
                self.ui
                    .button(cx, NEIGHBOUR_ADD_IDS.get(index).copied().unwrap_or(&[]))
                    .set_text(cx, add);
                self.ui
                    .button(cx, NEIGHBOUR_ADD_IDS.get(index).copied().unwrap_or(&[]))
                    .set_visible(cx, true);
            }
        }
        let more_groups = rows.len().saturating_sub(NEIGHBOUR_ROWS);
        self.ui
            .label(cx, ids!(neighbour_more))
            .set_visible(cx, more_groups > 0);
        if more_groups > 0 {
            self.ui
                .label(cx, ids!(neighbour_more))
                .set_text(cx, &format!("+ {more_groups} more groups"));
        }
        let legend = self.explore.legend();
        let kinds: Vec<LegendRow> = legend.kinds;
        let relations: Vec<LegendRow> = legend.relations;
        let extra_kinds = self.sync_legend_rows(cx, &kinds, &LEGEND_KIND_IDS, true);
        let extra_relations = self.sync_legend_rows(cx, &relations, &LEGEND_RELATION_IDS, false);
        let extra = extra_kinds.saturating_add(extra_relations);
        self.ui
            .label(cx, ids!(legend_more))
            .set_visible(cx, extra > 0);
        if extra > 0 {
            self.ui
                .label(cx, ids!(legend_more))
                .set_text(cx, &format!("+ {extra} more"));
        }
        let detail = self.explore_edge_detail(cx);
        self.ui
            .widget(cx, ids!(edge_card))
            .set_visible(cx, detail.is_some());
        if let Some((from, to, relation, source)) = detail {
            let text = format!(
                "{} — {} → {}",
                self.explore_label(&from),
                relation,
                self.explore_label(&to)
            );
            self.ui
                .label(cx, ids!(edge_card_relation))
                .set_text(cx, &text);
            self.ui
                .label(cx, ids!(edge_card_source))
                .set_text(cx, source_words(&source));
        }
        let query = self.explore_find_query.trim().to_owned();
        let count = if query.is_empty() {
            String::new()
        } else {
            match self.explore_find_matches().len() {
                0 => "No matches".to_owned(),
                1 => "1 match".to_owned(),
                n => format!("{n} matches · Enter to cycle"),
            }
        };
        self.ui
            .label(cx, ids!(explore_find_count))
            .set_text(cx, &count);
    }

    /// Writes one legend section's rows; returns how many rows did not fit.
    fn sync_legend_rows(
        &mut self,
        cx: &mut Cx,
        rows: &[LegendRow],
        ids: &[&[LiveId]],
        kinds: bool,
    ) -> usize {
        for (index, id) in ids.iter().enumerate() {
            let button = self.ui.button(cx, id);
            match rows.get(index) {
                Some(row) => {
                    let name = if kinds {
                        panel::kind_label(&row.name)
                    } else {
                        row.name.clone()
                    };
                    let hidden = if row.hidden { " · hidden" } else { "" };
                    button.set_text(cx, &format!("{name} · {}{hidden}", row.count));
                    button.set_visible(cx, true);
                }
                None => button.set_visible(cx, false),
            }
        }
        rows.len().saturating_sub(ids.len())
    }
}
