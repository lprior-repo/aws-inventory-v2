//! The explorer in the Relationships view. It holds the accumulated graph: a
//! resource's neighbourhood is seeded when Relationships opens, and each expand
//! merges the loader's answer in place. Plain clicks only select; the controls,
//! double-click and Enter map onto the explorer's own operations here.

use super::*;
use crate::dag::widget::{DagEdgeAction, DagView, EdgeDetail};
use crate::data::{Graph, Row};
use crate::explore::canvas::{self, Marks, NodeAction, Totals};
use crate::explore::panel::{self, LEGEND_ROWS, NEIGHBOUR_ROWS};
use crate::explore::pending::Purpose;
use crate::explore::{ExploreGraph, Hood, LegendRow, NeighbourRow, PageRequest, source_words};
use crate::table::badge::badge_colour;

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
const NEIGHBOUR_RELATION_IDS: [&[LiveId]; NEIGHBOUR_ROWS] = [
    ids!(neighbour_relation_text_0),
    ids!(neighbour_relation_text_1),
    ids!(neighbour_relation_text_2),
    ids!(neighbour_relation_text_3),
    ids!(neighbour_relation_text_4),
    ids!(neighbour_relation_text_5),
    ids!(neighbour_relation_text_6),
    ids!(neighbour_relation_text_7),
    ids!(neighbour_relation_text_8),
    ids!(neighbour_relation_text_9),
    ids!(neighbour_relation_text_10),
    ids!(neighbour_relation_text_11),
];
const NEIGHBOUR_KIND_IDS: [&[LiveId]; NEIGHBOUR_ROWS] = [
    ids!(neighbour_kind_0),
    ids!(neighbour_kind_1),
    ids!(neighbour_kind_2),
    ids!(neighbour_kind_3),
    ids!(neighbour_kind_4),
    ids!(neighbour_kind_5),
    ids!(neighbour_kind_6),
    ids!(neighbour_kind_7),
    ids!(neighbour_kind_8),
    ids!(neighbour_kind_9),
    ids!(neighbour_kind_10),
    ids!(neighbour_kind_11),
];
const NEIGHBOUR_COUNT_IDS: [&[LiveId]; NEIGHBOUR_ROWS] = [
    ids!(neighbour_count_0),
    ids!(neighbour_count_1),
    ids!(neighbour_count_2),
    ids!(neighbour_count_3),
    ids!(neighbour_count_4),
    ids!(neighbour_count_5),
    ids!(neighbour_count_6),
    ids!(neighbour_count_7),
    ids!(neighbour_count_8),
    ids!(neighbour_count_9),
    ids!(neighbour_count_10),
    ids!(neighbour_count_11),
];
const LEGEND_SWATCH_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_swatch_0),
    ids!(legend_swatch_1),
    ids!(legend_swatch_2),
    ids!(legend_swatch_3),
    ids!(legend_swatch_4),
    ids!(legend_swatch_5),
    ids!(legend_swatch_6),
    ids!(legend_swatch_7),
    ids!(legend_swatch_8),
    ids!(legend_swatch_9),
    ids!(legend_swatch_10),
    ids!(legend_swatch_11),
    ids!(legend_swatch_12),
    ids!(legend_swatch_13),
    ids!(legend_swatch_14),
    ids!(legend_swatch_15),
];
const LEGEND_KIND_ROW_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_kind_row_0),
    ids!(legend_kind_row_1),
    ids!(legend_kind_row_2),
    ids!(legend_kind_row_3),
    ids!(legend_kind_row_4),
    ids!(legend_kind_row_5),
    ids!(legend_kind_row_6),
    ids!(legend_kind_row_7),
    ids!(legend_kind_row_8),
    ids!(legend_kind_row_9),
    ids!(legend_kind_row_10),
    ids!(legend_kind_row_11),
    ids!(legend_kind_row_12),
    ids!(legend_kind_row_13),
    ids!(legend_kind_row_14),
    ids!(legend_kind_row_15),
];
const LEGEND_KIND_NAME_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_kind_name_0),
    ids!(legend_kind_name_1),
    ids!(legend_kind_name_2),
    ids!(legend_kind_name_3),
    ids!(legend_kind_name_4),
    ids!(legend_kind_name_5),
    ids!(legend_kind_name_6),
    ids!(legend_kind_name_7),
    ids!(legend_kind_name_8),
    ids!(legend_kind_name_9),
    ids!(legend_kind_name_10),
    ids!(legend_kind_name_11),
    ids!(legend_kind_name_12),
    ids!(legend_kind_name_13),
    ids!(legend_kind_name_14),
    ids!(legend_kind_name_15),
];
const LEGEND_KIND_COUNT_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_kind_count_0),
    ids!(legend_kind_count_1),
    ids!(legend_kind_count_2),
    ids!(legend_kind_count_3),
    ids!(legend_kind_count_4),
    ids!(legend_kind_count_5),
    ids!(legend_kind_count_6),
    ids!(legend_kind_count_7),
    ids!(legend_kind_count_8),
    ids!(legend_kind_count_9),
    ids!(legend_kind_count_10),
    ids!(legend_kind_count_11),
    ids!(legend_kind_count_12),
    ids!(legend_kind_count_13),
    ids!(legend_kind_count_14),
    ids!(legend_kind_count_15),
];
const LEGEND_RELATION_ROW_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_relation_row_0),
    ids!(legend_relation_row_1),
    ids!(legend_relation_row_2),
    ids!(legend_relation_row_3),
    ids!(legend_relation_row_4),
    ids!(legend_relation_row_5),
    ids!(legend_relation_row_6),
    ids!(legend_relation_row_7),
    ids!(legend_relation_row_8),
    ids!(legend_relation_row_9),
    ids!(legend_relation_row_10),
    ids!(legend_relation_row_11),
    ids!(legend_relation_row_12),
    ids!(legend_relation_row_13),
    ids!(legend_relation_row_14),
    ids!(legend_relation_row_15),
];
const LEGEND_RELATION_NAME_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_relation_name_0),
    ids!(legend_relation_name_1),
    ids!(legend_relation_name_2),
    ids!(legend_relation_name_3),
    ids!(legend_relation_name_4),
    ids!(legend_relation_name_5),
    ids!(legend_relation_name_6),
    ids!(legend_relation_name_7),
    ids!(legend_relation_name_8),
    ids!(legend_relation_name_9),
    ids!(legend_relation_name_10),
    ids!(legend_relation_name_11),
    ids!(legend_relation_name_12),
    ids!(legend_relation_name_13),
    ids!(legend_relation_name_14),
    ids!(legend_relation_name_15),
];
const LEGEND_RELATION_COUNT_IDS: [&[LiveId]; LEGEND_ROWS] = [
    ids!(legend_relation_count_0),
    ids!(legend_relation_count_1),
    ids!(legend_relation_count_2),
    ids!(legend_relation_count_3),
    ids!(legend_relation_count_4),
    ids!(legend_relation_count_5),
    ids!(legend_relation_count_6),
    ids!(legend_relation_count_7),
    ids!(legend_relation_count_8),
    ids!(legend_relation_count_9),
    ids!(legend_relation_count_10),
    ids!(legend_relation_count_11),
    ids!(legend_relation_count_12),
    ids!(legend_relation_count_13),
    ids!(legend_relation_count_14),
    ids!(legend_relation_count_15),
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
    /// Echoed by the worker's one answer; see `explore::pending`.
    pub(super) ticket: u64,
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
    /// Whether a window of `width` closes the open panel: the panel shuts below the
    /// breakpoint, and the user reopens it.
    pub(super) fn panel_closes_on_resize(open: bool, width: f64) -> bool {
        open && width < EXPLORE_PANEL_BREAKPOINT
    }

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
    fn explore_edge_detail(&self, cx: &mut Cx) -> Option<EdgeDetail> {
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

    /// Hover on a neighbour row shows its kind in full when the panel cuts it short.
    fn handle_neighbour_tips(&mut self, cx: &mut Cx, actions: &Actions) {
        for (index, row_id) in NEIGHBOUR_ROW_IDS.iter().enumerate() {
            let row = self.ui.view(cx, row_id);
            let kind = self
                .ui
                .label(cx, NEIGHBOUR_KIND_IDS.get(index).copied().unwrap_or(&[]));
            if row.finger_hover_in(actions).is_some() {
                let text = kind.text();
                let cut = crate::tips::label_is_cut_short(cx, &kind);
                let request = match crate::tips::group_tip(cut, &[&text]) {
                    Some(tip) => crate::tips::TipRequest::Show {
                        rect: row.area().rect(cx),
                        text: tip,
                        side: TooltipPosition::Left,
                    },
                    None => crate::tips::TipRequest::Hide,
                };
                self.apply_tip(cx, request);
            } else if row.finger_hover_out(actions).is_some() {
                self.apply_tip(cx, crate::tips::TipRequest::Hide);
            }
        }
    }

    /// The side panel's actions: toggle, legend, neighbours, find and the edge card.
    fn handle_explore_panel(&mut self, cx: &mut Cx, actions: &Actions) {
        if self
            .ui
            .button(cx, ids!(explore_panel_toggle))
            .clicked(actions)
        {
            self.explore_panel_pref = Some(!self.explore_panel_open());
            // The canvas changes width with the panel, so the graph frames again as Fit does.
            self.explore_reframe = true;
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
        self.handle_neighbour_tips(cx, actions);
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
            let stacks = rows.iter().filter_map(|row| row.stack.clone()).collect();
            self.explore_unfold_all(cx, stacks);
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
        if let Some(EdgeDetail { from, to, .. }) = self.explore_edge_detail(cx) {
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
        self.explore_seed_row(cx, row);
    }

    /// Starts the explorer over at `row`: the previous graph, history and loads go.
    fn explore_seed_row(&mut self, cx: &mut Cx, row: Row) {
        self.explore = ExploreGraph::default();
        self.explore_rows.clear();
        self.explore_seed = None;
        self.explore_seed_rows.clear();
        self.explore_failed = None;
        self.map_history.clear();
        self.explore_pending.restart();
        self.explore_outbox.clear();
        let ticket = self.next_explore_ticket();
        self.explore_pending
            .request(Purpose::Seed, row.clone(), ticket);
        self.explore_load(
            cx,
            Load {
                row,
                page: None,
                ticket,
            },
        );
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
        if !self.explore_pending.expand_is_new(&id) {
            self.refresh(cx);
            return;
        }
        let ticket = self.next_explore_ticket();
        self.explore_pending
            .request(Purpose::Expand, row.clone(), ticket);
        self.explore_load(
            cx,
            Load {
                row,
                page: None,
                ticket,
            },
        );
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
    fn explore_answer(
        &mut self,
        ticket: u64,
        graph: &Graph,
        successful: bool,
    ) -> Option<ExploreAnswer> {
        let pending = self.explore_pending.take(ticket)?;
        if !successful {
            // A failed load changes nothing: no merge, no expanded mark, no empty seed.
            self.explore_failed =
                crate::explore::pending::Pendings::retry_target(&pending.purpose, &pending.row);
            return None;
        }
        Some(ExploreAnswer {
            purpose: pending.purpose,
            hood: canvas::seed_hood(graph, &pending.row),
            rows: graph.nodes.clone(),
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
                self.explore_seed_rows = std::iter::once(root_row.clone())
                    .chain(rows.iter().cloned())
                    .map(|row| (row.key.clone(), row))
                    .collect();
                self.explore_reframe = true;
            }
            Purpose::Expand => {
                self.explore.merge(&hood);
                self.explore.visit(&hood.root);
            }
            Purpose::Page(stack) => {
                self.explore.absorb_page(&stack, &hood);
                self.explore.unfold(&stack);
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
        if moved == 0
            && let Some(request) = self.explore.next_page(id)
        {
            self.request_explore_page(cx, id, request);
        }
        self.refresh(cx);
    }

    /// Adds one step of each stack. Capacity is read fresh for every stack, so room freed
    /// by a collapse counts at once.
    pub(super) fn explore_unfold_all(&mut self, cx: &mut Cx, stacks: Vec<String>) {
        for stack in &stacks {
            self.explore_unfold(cx, stack);
        }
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
        let purpose = Purpose::Page(stack.to_owned());
        // A page already asked for is in flight; a second click must not ask again.
        if self.explore_pending.contains(&row.key, &purpose) {
            return;
        }
        let ticket = self.next_explore_ticket();
        self.explore_pending.request(purpose, row.clone(), ticket);
        self.explore_load(
            cx,
            Load {
                row,
                page: Some(page),
                ticket,
            },
        );
    }

    /// A ticket no other explorer request has.
    fn next_explore_ticket(&mut self) -> u64 {
        self.explore_ticket = self.explore_ticket.saturating_add(1);
        self.explore_ticket
    }

    /// Sends a load now, or queues it behind the load in flight.
    pub(super) fn explore_load(&mut self, cx: &mut Cx, load: Load) {
        if let Some(next) = self.explore_outbox.offer(load.ticket, load) {
            self.send_explore_loads(cx, next);
        }
    }

    /// The one answer to an explorer request arrives. A loaded answer merges by its
    /// ticket; a superseded one only drops the request. Either way the outbox releases
    /// the next load for this ticket, exactly once.
    pub(super) fn apply_explore_outcome(
        &mut self,
        cx: &mut Cx,
        ticket: u64,
        outcome: crate::worker::ExploreOutcome,
    ) {
        match outcome {
            crate::worker::ExploreOutcome::Loaded { graph, error } => {
                let successful = error.is_none();
                let answer = self.explore_answer(ticket, &graph, successful);
                // A page only brings members into the explorer; the inspector keeps its list.
                let page = matches!(
                    answer.as_ref().map(|answer| &answer.purpose),
                    Some(Purpose::Page(_))
                );
                let accepted = if page {
                    true
                } else {
                    self.apply_graph_event(cx, graph, error)
                };
                if let Some(answer) = answer {
                    self.apply_explore_answer(answer);
                }
                if accepted && successful {
                    self.graph_access_error = None;
                }
            }
            crate::worker::ExploreOutcome::Superseded => {
                // A seed cut short by another explorer request is offered again, not lost.
                if let Some(pending) = self.explore_pending.take(ticket) {
                    self.explore_failed = crate::explore::pending::Pendings::retry_target(
                        &pending.purpose,
                        &pending.row,
                    );
                }
            }
        }
        if let Some(next) = self.explore_outbox.settled(ticket) {
            self.send_explore_loads(cx, next);
        }
    }

    /// Sends `first`; a load that cannot be sent is dropped with a visible error and the
    /// next queued load is tried, so the outbox never stalls on a failed send.
    fn send_explore_loads(&mut self, cx: &mut Cx, first: Load) {
        let mut next = Some(first);
        while let Some(load) = next.take() {
            let ticket = load.ticket;
            let sent = match &load.page {
                Some(group) => self.send_explore_page(&load.row, group.clone(), ticket),
                None => self.send_explore_expand(&load.row, ticket),
            };
            match sent {
                Ok(()) => break,
                Err(error) => {
                    self.explore_pending.cancel(ticket);
                    if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                        table.graph_request_failed(cx, error);
                    }
                    next = self.explore_outbox.settled(ticket);
                }
            }
        }
    }

    fn send_explore_expand(&self, row: &crate::data::Row, ticket: u64) -> Result<(), String> {
        let node = inventory_read::model::GraphNode {
            account: row.account.clone(),
            region: row.region.clone(),
            kind: row.kind.clone(),
            id: row.id.clone(),
        };
        self.worker.as_ref().map_or_else(
            || Err("inventory worker is not running".to_owned()),
            |worker| worker.expand_explored(node, true, Some(ticket)),
        )
    }

    fn send_explore_page(
        &self,
        row: &crate::data::Row,
        group: crate::worker::GroupPageRequest,
        ticket: u64,
    ) -> Result<(), String> {
        let node = inventory_read::model::GraphNode {
            account: row.account.clone(),
            region: row.region.clone(),
            kind: row.kind.clone(),
            id: row.id.clone(),
        };
        self.worker.as_ref().map_or_else(
            || Err("inventory worker is not running".to_owned()),
            |worker| worker.page(node, group, ticket),
        )
    }

    /// Retry for a seed that did not load: seeds the same resource again.
    pub(super) fn explore_retry(&mut self, cx: &mut Cx) {
        if let Some(row) = self.explore_failed.clone() {
            self.explore_seed_row(cx, row);
        }
    }

    /// The next Back target. Once the explorer is shown, entries no longer drawn are
    /// skipped, so Back never selects a resource that is not on the canvas.
    pub(super) fn back_target(&mut self) -> Option<Row> {
        // An entry is drawn when its node is on the canvas now: a folded member is not.
        let drawn: Vec<bool> = if self.explore_active() {
            let shown: std::collections::HashSet<String> = self
                .explore
                .visible()
                .nodes
                .into_iter()
                .map(|node| node.id)
                .collect();
            self.map_history
                .iter()
                .map(|row| shown.contains(&row.key))
                .collect()
        } else {
            vec![true; self.map_history.len()]
        };
        let index = crate::explore::history::back_index(&drawn)?;
        let target = self.map_history.get(index).cloned();
        self.map_history.truncate(index);
        target
    }

    /// Forgets the explorer and its loads when the worker or database changes. A seed
    /// still waiting becomes the retry target, so the view is never silently empty.
    pub(super) fn reset_explorer(&mut self, cx: &mut Cx) {
        let interrupted = self.explore_pending.waiting_seed();
        self.explore = ExploreGraph::default();
        self.explore_rows.clear();
        self.explore_seed = None;
        self.explore_seed_rows.clear();
        self.explore_stack = None;
        self.explore_reframe = true;
        self.explore_pending.restart();
        self.explore_outbox.clear();
        self.map_history.clear();
        self.explore_failed = interrupted;
        self.clear_explore_selection(cx);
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
        self.map_history.clear();
        self.explore_reframe = true;
        // Collapses pruned the seed's rows; the seed's own answer brings them back.
        self.explore_rows = self.explore_seed_rows.clone();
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
            dag.fit_around(cx, &root);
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
        if self.ui.button(cx, ids!(explore_retry)).clicked(actions) {
            self.explore_retry(cx);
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
        let failed = self.explore.is_empty() && self.explore_failed.is_some();
        self.ui
            .widget(cx, ids!(explore_retry))
            .set_visible(cx, failed);
        let status = if failed {
            "Relationships did not load. Retry seeds it again.".to_owned()
        } else if self.explore.is_empty() {
            String::new()
        } else {
            let totals: Totals = canvas::totals(&self.explore);
            let limit = canvas::limit_note(self.explore.node_count(), self.explore.held());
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
        let fold = |closed: bool| if closed { "▸" } else { "▾" };
        self.ui
            .button(cx, ids!(explore_neighbours_toggle))
            .set_text(
                cx,
                &format!(
                    "{} NEIGHBOURS · {}",
                    fold(self.explore_neighbours_closed),
                    rows.len()
                ),
            );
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
            let Some(row) = row else {
                continue;
            };
            let partial = if row.partial { "+" } else { "" };
            self.ui
                .label(
                    cx,
                    NEIGHBOUR_RELATION_IDS.get(index).copied().unwrap_or(&[]),
                )
                .set_text(cx, &format!("{} {}", row.arrow(), row.relation));
            self.ui
                .label(cx, NEIGHBOUR_KIND_IDS.get(index).copied().unwrap_or(&[]))
                .set_text(cx, &panel::kind_label(&row.kind));
            self.ui
                .label(cx, NEIGHBOUR_COUNT_IDS.get(index).copied().unwrap_or(&[]))
                .set_text(cx, &format!("{} of {}{partial}", row.shown, row.total));
            let add = NEIGHBOUR_ADD_IDS.get(index).copied().unwrap_or(&[]);
            let refused = row
                .stack
                .as_deref()
                .is_some_and(|stack| self.explore.page_refused(stack));
            let (text, enabled) = if refused {
                ("Limit", false)
            } else if row.stack.is_some() {
                ("Add", true)
            } else {
                ("Shown", false)
            };
            let button = self.ui.button(cx, add);
            button.set_text(cx, text);
            button.set_visible(cx, true);
            button.set_enabled(cx, enabled);
        }
        let more_groups = rows.len().saturating_sub(NEIGHBOUR_ROWS);
        self.ui
            .label(cx, ids!(neighbour_more))
            .set_visible(cx, more_groups > 0);
        if more_groups > 0 {
            self.ui.label(cx, ids!(neighbour_more)).set_text(
                cx,
                &if more_groups == 1 {
                    "+ 1 more group".to_owned()
                } else {
                    format!("+ {more_groups} more groups")
                },
            );
        }
        let legend = self.explore.legend();
        let kinds: Vec<LegendRow> = legend.kinds;
        let relations: Vec<LegendRow> = legend.relations;
        self.ui.button(cx, ids!(explore_legend_toggle)).set_text(
            cx,
            &format!(
                "{} LEGEND · {} kinds · {} relations",
                fold(self.explore_legend_closed),
                kinds.len(),
                relations.len()
            ),
        );
        let extra_kinds = self.sync_kind_rows(cx, &kinds);
        let extra_relations = self.sync_relation_rows(cx, &relations);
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
        if let Some(EdgeDetail {
            from,
            to,
            relation,
            provenance,
        }) = detail
        {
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
                .set_text(cx, source_words(&provenance));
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

    /// Writes the kind legend: swatch in the kind's colour, name, count, and a toggle.
    /// Hidden rows are dimmed and their toggle offers to show. Returns the rows that
    /// did not fit.
    fn sync_kind_rows(&mut self, cx: &mut Cx, rows: &[LegendRow]) -> usize {
        for (index, row) in rows.iter().enumerate().take(LEGEND_ROWS) {
            self.ui
                .widget(cx, LEGEND_KIND_ROW_IDS.get(index).copied().unwrap_or(&[]))
                .set_visible(cx, true);
            let name = panel::kind_label(&row.name);
            let colour = badge_colour(&row.name);
            let mut swatch = self
                .ui
                .view(cx, LEGEND_SWATCH_IDS.get(index).copied().unwrap_or(&[]));
            script_apply_eval!(cx, swatch, { draw_bg +: { color: #(colour) } });
            let mut label = self
                .ui
                .label(cx, LEGEND_KIND_NAME_IDS.get(index).copied().unwrap_or(&[]));
            label.set_text(cx, &name);
            if row.hidden {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_faint } });
            } else {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_secondary } });
            }
            self.ui
                .label(cx, LEGEND_KIND_COUNT_IDS.get(index).copied().unwrap_or(&[]))
                .set_text(cx, &row.count.to_string());
            self.ui
                .button(cx, LEGEND_KIND_IDS.get(index).copied().unwrap_or(&[]))
                .set_text(cx, if row.hidden { "Show" } else { "Hide" });
        }
        for index in rows.len()..LEGEND_ROWS {
            self.ui
                .widget(cx, LEGEND_KIND_ROW_IDS.get(index).copied().unwrap_or(&[]))
                .set_visible(cx, false);
        }
        rows.len().saturating_sub(LEGEND_ROWS)
    }

    /// Writes the relation legend: name, count and a toggle. Returns the rows that did
    /// not fit.
    fn sync_relation_rows(&mut self, cx: &mut Cx, rows: &[LegendRow]) -> usize {
        for index in 0..LEGEND_ROWS {
            let row = rows.get(index);
            self.ui
                .widget(
                    cx,
                    LEGEND_RELATION_ROW_IDS.get(index).copied().unwrap_or(&[]),
                )
                .set_visible(cx, row.is_some());
            let Some(row) = row else {
                continue;
            };
            let mut label = self.ui.label(
                cx,
                LEGEND_RELATION_NAME_IDS.get(index).copied().unwrap_or(&[]),
            );
            label.set_text(cx, &row.name);
            if row.hidden {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_faint } });
            } else {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_secondary } });
            }
            self.ui
                .label(
                    cx,
                    LEGEND_RELATION_COUNT_IDS.get(index).copied().unwrap_or(&[]),
                )
                .set_text(cx, &row.count.to_string());
            self.ui
                .button(cx, LEGEND_RELATION_IDS.get(index).copied().unwrap_or(&[]))
                .set_text(cx, if row.hidden { "Show" } else { "Hide" });
        }
        rows.len().saturating_sub(LEGEND_ROWS)
    }
}

/// Below this width or height the window is compact: the canvas hint moves to the footer.
pub(crate) fn compact(width: f64, height: f64) -> bool {
    width < 1100.0 || height < 700.0
}

#[cfg(test)]
mod compact_tests {
    use super::compact;

    #[test]
    fn given_a_wide_and_tall_window_when_checked_then_it_is_not_compact() {
        assert!(!compact(1440.0, 900.0));
    }

    #[test]
    fn given_a_narrow_window_when_checked_then_it_is_compact() {
        assert!(compact(1099.0, 900.0));
    }

    #[test]
    fn given_a_short_window_when_checked_then_it_is_compact() {
        assert!(compact(1440.0, 699.0));
    }

    #[test]
    fn given_exactly_the_thresholds_when_checked_then_it_is_not_compact() {
        assert!(!compact(1100.0, 700.0));
    }
}

#[cfg(test)]
mod panel_resize_tests {
    use super::App;

    #[test]
    fn given_open_panel_when_window_narrows_below_breakpoint_then_it_closes() {
        assert!(App::panel_closes_on_resize(true, 960.0));
    }

    #[test]
    fn given_closed_panel_when_window_narrows_then_nothing_changes() {
        assert!(!App::panel_closes_on_resize(false, 960.0));
    }

    #[test]
    fn given_open_panel_when_window_is_wide_then_it_stays_open() {
        assert!(!App::panel_closes_on_resize(true, 1_440.0));
    }
}
