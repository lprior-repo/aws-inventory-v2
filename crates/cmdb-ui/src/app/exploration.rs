use super::{App, ResourceTable, ViewMode};
use crate::dag::widget::{DagEdgeAction, DagView, EdgeDetail};
use crate::data::{Graph, Row};
use crate::explore::canvas::{self, Marks, NodeAction, Totals};
use crate::explore::panel::{self, LEGEND_ROWS, NEIGHBOUR_ROWS};
use crate::explore::pending::Purpose;
use crate::explore::{ExploreGraph, Hood, LegendRow, NeighbourRow, PageRequest, source_words};
use crate::table::badge::badge_colour;
use makepad_widgets::{
    Actions, ButtonWidgetRefExt, Cx, LabelWidgetRefExt, LiveId, Rect, ScriptApply, ScriptMod,
    TextInputWidgetRefExt, TooltipPosition, ViewWidgetRefExt, ids, script_apply_eval,
};

const CRUMBS: usize = 8;
const CRUMB_CHARS: usize = 18;
const HISTORY_CAP: usize = 32;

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

pub(super) struct ExpansionError {
    target: String,
    pub(super) message: String,
}

fn legend_id<'a>(ids: &'a [&'a [LiveId]; LEGEND_ROWS], index: usize) -> &'a [LiveId] {
    ids.get(index).copied().unwrap_or(&[])
}

pub(super) struct ExploreAnswer {
    purpose: Purpose,
    hood: Hood,
    rows: Vec<Row>,
    root_row: Row,
}

pub(super) struct Load {
    pub(super) row: Row,
    pub(super) page: Option<crate::worker::GroupPageRequest>,
    pub(super) ticket: u64,
}

impl App {
    pub(super) fn explore_active(&self) -> bool {
        self.view_mode == ViewMode::Graph
            && self.topology_graph().is_none()
            && !self.explore.is_empty()
    }

    pub(super) fn explore_drawn(&self) -> Option<(Graph, Marks)> {
        self.explore_active().then(|| {
            let (graph, mut marks) = canvas::drawn(&self.explore.visible());
            marks.found = self.explore_find_matches().into_iter().collect();
            (graph, marks)
        })
    }

    pub(super) fn resize_explore_panel(&mut self, cx: &mut Cx, old_width: f64) {
        let wide = self.window_width >= EXPLORE_PANEL_BREAKPOINT;
        if wide == (old_width >= EXPLORE_PANEL_BREAKPOINT) {
            return;
        }
        if !wide {
            self.explore_panel_pref = Some(false);
        }
        self.sync_explore_panel_visibility(cx);
    }

    fn explore_panel_open(&self) -> bool {
        self.explore_panel_pref
            .unwrap_or(self.window_width >= EXPLORE_PANEL_BREAKPOINT)
    }

    fn explore_find_matches(&self) -> Vec<String> {
        let query = self.explore_find_query.trim();
        if query.is_empty() {
            return Vec::new();
        }
        self.explore.find(query)
    }

    fn explore_edge_detail(&self, cx: &mut Cx) -> Option<EdgeDetail> {
        let widget = self.ui.widget(cx, ids!(dag));
        let dag = widget.borrow::<DagView>()?;
        let slot = dag.selected_edge()?;
        dag.edge_detail(slot)
    }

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

    fn clear_explore_selection(&mut self, cx: &mut Cx) {
        let widget = self.ui.widget(cx, ids!(dag));
        if let Some(mut dag) = widget.borrow_mut::<DagView>() {
            dag.clear_selection(cx);
        }
        if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
            table.deselect_keeping_graph(cx);
        }
    }

    fn after_legend_toggle(&mut self, cx: &mut Cx) {
        self.clear_explore_edge(cx);
        if let Some(row) = self.selected_row(cx)
            && !self.explore.selection_shown(&row.key)
        {
            self.clear_explore_selection(cx);
        }
        self.refresh(cx);
    }

    fn handle_neighbour_tips(&mut self, cx: &mut Cx, actions: &Actions) {
        for (index, row_id) in NEIGHBOUR_ROW_IDS.iter().enumerate() {
            let row = self.ui.view(cx, row_id);
            let kind = self
                .ui
                .label(cx, NEIGHBOUR_KIND_IDS.get(index).copied().unwrap_or(&[]));
            if row.finger_hover_in(actions).is_some() {
                let text = kind.text();
                let cut = crate::tips::label_is_cut_short(cx, &kind);
                let request = neighbour_tip_request(cut, &text, || row.area().rect(cx));
                self.apply_tip(cx, request);
                continue;
            }
            if row.finger_hover_out(actions).is_some() {
                self.apply_tip(cx, crate::tips::TipRequest::Hide);
            }
        }
    }

    fn handle_explore_panel(&mut self, cx: &mut Cx, actions: &Actions) {
        if self
            .ui
            .button(cx, ids!(explore_panel_toggle))
            .clicked(actions)
        {
            self.explore_panel_pref = Some(!self.explore_panel_open());
            self.sync_explore_panel_visibility(cx);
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
        self.handle_explore_legend(cx, actions);
        self.handle_neighbour_buttons(cx, actions);
        self.handle_explore_search(cx, actions);
    }
    fn handle_explore_legend(&mut self, cx: &mut Cx, actions: &Actions) {
        for (index, id) in LEGEND_KIND_IDS.iter().enumerate() {
            if self.ui.button(cx, id).clicked(actions)
                && let Some(row) = self.explore.legend().kinds.get(index)
            {
                self.explore.set_kind_hidden(&row.name, !row.hidden);
                self.after_legend_toggle(cx);
            }
        }
        for (index, id) in LEGEND_RELATION_IDS.iter().enumerate() {
            if self.ui.button(cx, id).clicked(actions)
                && let Some(row) = self.explore.legend().relations.get(index)
            {
                self.explore.set_relation_hidden(&row.name, !row.hidden);
                self.after_legend_toggle(cx);
            }
        }
    }
    fn handle_neighbour_buttons(&mut self, cx: &mut Cx, actions: &Actions) {
        self.handle_neighbour_tips(cx, actions);
        let selected = self.selected_row(cx);
        let rows = selected
            .as_ref()
            .map_or_else(Vec::new, |row| self.explore.neighbour_rows(&row.key));
        for (index, id) in NEIGHBOUR_ADD_IDS.iter().enumerate() {
            if self.ui.button(cx, id).clicked(actions)
                && let Some(stack) = rows.get(index).and_then(|row| row.stack.as_deref())
            {
                self.explore_unfold(cx, stack);
            }
        }
        if self.ui.button(cx, ids!(neighbour_add_all)).clicked(actions) {
            let stacks = rows.into_iter().filter_map(|row| row.stack).collect();
            self.explore_unfold_all(cx, stacks);
        }
        if self.ui.button(cx, ids!(neighbour_expand)).clicked(actions)
            && let Some(row) = selected
        {
            self.explore_expand(cx, row);
        }
    }
    fn handle_explore_search(&mut self, cx: &mut Cx, actions: &Actions) {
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
            self.next_explore_match(cx);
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
    fn next_explore_match(&mut self, cx: &mut Cx) {
        let matches = self.explore_find_matches();
        if let Some(index) = panel::next_match(matches.len(), self.explore_find_at) {
            self.explore_find_at = Some(index);
            if let Some(id) = matches.get(index) {
                self.clear_explore_edge(cx);
                if let Some(row) = self.explore_rows.get(id).cloned() {
                    self.explore_seed_row(cx, row);
                } else {
                    self.explore_select(cx, id);
                }
                self.explore_centre_selected(cx);
            }
        }
    }

    pub(super) fn explore_seed_selected(&mut self, cx: &mut Cx) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        if self.explore.root() == Some(row.key.as_str()) {
            return;
        }
        self.explore_seed_row(cx, row);
    }

    pub(super) fn refresh_explorer(&mut self, cx: &mut Cx) {
        if !std::mem::take(&mut self.estate_reload_pending) || crate::data::deployed_only() {
            return;
        }
        let Some(row) = self
            .explore
            .root()
            .and_then(|root| self.explore_rows.get(root))
            .cloned()
        else {
            return;
        };
        if self.explore_active() {
            self.explore_select_row(cx, row.clone());
        }
        self.explore_seed_row(cx, row);
    }

    pub(super) fn replace_explorer_scope(&mut self, cx: &mut Cx, rows: &[Row], usable: bool) {
        let waiting = self.explore_pending.waiting_seed();
        let root = self
            .explore
            .root()
            .or_else(|| waiting.as_ref().map(|row| row.key.as_str()));
        let replacement = root
            .filter(|_| usable)
            .and_then(|key| rows.iter().find(|row| row.key == key))
            .cloned();
        self.clear_explorer_cache();
        self.explore_failed = None;
        self.drill_gesture = Default::default();
        self.resource_menu = None;
        if self
            .inventory_return_key
            .as_ref()
            .is_some_and(|key| !rows.iter().any(|row| &row.key == key))
        {
            self.inventory_return_key = None;
        }
        if self
            .selected_row(cx)
            .is_some_and(|old| !rows.iter().any(|row| row.key == old.key))
        {
            self.investigation_override = None;
            self.clear_explore_selection(cx);
        } else {
            self.clear_explore_edge(cx);
        }
        if let Some(row) = replacement {
            if self.view_mode == ViewMode::Graph {
                self.explore_select_row(cx, row.clone());
            }
            self.enqueue_explorer_seed(cx, row);
        }
    }

    pub(super) fn explore_seed_row(&mut self, cx: &mut Cx, row: Row) {
        self.clear_explorer_cache();
        self.explore_failed = None;
        self.enqueue_explorer_seed(cx, row);
    }

    fn enqueue_explorer_seed(&mut self, cx: &mut Cx, row: Row) {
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

    pub(super) fn explore_select(&mut self, cx: &mut Cx, id: &str) {
        if canvas::is_stack(id) {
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
            if let Some(present_previous) = previous {
                self.push_map_history(present_previous);
            }
            self.explore.visit(id);
        }
        self.refresh(cx);
    }
    pub(super) fn push_map_history(&mut self, present_previous: Row) {
        if self.map_history.len() == HISTORY_CAP {
            self.map_history.pop_front();
        }
        self.map_history.push_back(present_previous);
    }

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

    pub(super) fn explore_open(&mut self, cx: &mut Cx, id: &str) {
        match canvas::open_action(id) {
            NodeAction::Expand(expand_id) => {
                if let Some(row) = self.explore_rows.get(&expand_id).cloned() {
                    self.explore_expand(cx, row);
                }
            }
            NodeAction::Unfold(unfold_id) => self.explore_unfold(cx, &unfold_id),
            NodeAction::Select(select_id) => self.explore_select(cx, &select_id),
        }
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
                self.expansion_error = None;
                self.explore_failed = None;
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

    pub(super) fn explore_unfold(&mut self, cx: &mut Cx, id: &str) {
        let moved = self.explore.unfold(id);
        if moved == 0
            && let Some(request) = self.explore.next_page(id)
        {
            self.request_explore_page(cx, id, request);
        }
        self.refresh(cx);
    }

    pub(super) fn explore_unfold_all(&mut self, cx: &mut Cx, stacks: Vec<String>) {
        for stack in &stacks {
            self.explore_unfold(cx, stack);
        }
    }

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

    fn next_explore_ticket(&mut self) -> u64 {
        self.explore_ticket = self.explore_ticket.saturating_add(1);
        self.explore_ticket
    }

    pub(super) fn explore_load(&mut self, cx: &mut Cx, load: Load) {
        if let Some(next) = self.explore_outbox.offer(load.ticket, load) {
            self.send_explore_loads(cx, next);
        }
    }

    pub(super) fn apply_explore_outcome(
        &mut self,
        cx: &mut Cx,
        ticket: u64,
        outcome: crate::worker::ExploreOutcome,
    ) {
        if let Some(pending) = self.explore_pending.take(ticket) {
            self.complete_explore_load(cx, pending, outcome);
        }
        if let Some(next) = self.explore_outbox.settled(ticket) {
            self.send_explore_loads(cx, next);
        }
    }

    fn complete_explore_load(
        &mut self,
        cx: &mut Cx,
        pending: crate::explore::pending::Pending,
        outcome: crate::worker::ExploreOutcome,
    ) {
        let target = match &pending.purpose {
            Purpose::Seed => None,
            Purpose::Expand => Some(&pending.root),
            Purpose::Page(stack) => Some(stack),
        };
        if let Some(present_target) = target {
            if !self.explore.contains(present_target) {
                return;
            }
            if self
                .expansion_error
                .as_ref()
                .is_some_and(|error| &error.target == present_target)
            {
                self.expansion_error = None;
            }
        }
        match outcome {
            crate::worker::ExploreOutcome::Loaded {
                graph,
                error: Some(message),
            } => self.fail_explore_load(cx, pending, Some(graph), message),
            crate::worker::ExploreOutcome::Loaded {
                mut graph,
                error: None,
            } => {
                self.scope_graph(cx, &mut graph);
                if crate::data::deployed_only()
                    && !graph.nodes.iter().any(|row| row.key == pending.root)
                {
                    return;
                }
                let answer = ExploreAnswer {
                    purpose: pending.purpose,
                    hood: canvas::seed_hood(&graph, &pending.row),
                    rows: graph.nodes.clone(),
                    root_row: pending.row,
                };
                if matches!(answer.purpose, Purpose::Page(_))
                    || self.apply_scoped_graph(cx, graph, None)
                {
                    self.graph_access_error = None;
                }
                self.apply_explore_answer(answer);
            }
            crate::worker::ExploreOutcome::Superseded => {
                self.explore_failed =
                    crate::explore::pending::Pendings::retry_target(&pending.purpose, &pending.row);
            }
        }
    }

    fn fail_explore_load(
        &mut self,
        cx: &mut Cx,
        pending: crate::explore::pending::Pending,
        graph: Option<Graph>,
        message: String,
    ) {
        let target = match pending.purpose {
            Purpose::Seed => {
                self.explore_failed = Some(pending.row);
                self.fail_seed_load(cx, graph, message);
                return;
            }
            Purpose::Expand => pending.root,
            Purpose::Page(stack) => stack,
        };
        if self.explore.contains(&target) {
            self.expansion_error = Some(ExpansionError { target, message });
        }
    }

    fn fail_seed_load(&mut self, cx: &mut Cx, graph: Option<Graph>, message: String) {
        let Some(present_graph) = graph else {
            if let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>() {
                table.graph_request_failed(cx, message);
            }
            return;
        };
        self.apply_scoped_graph(cx, present_graph, Some(message));
    }
    fn send_explore_loads(&mut self, cx: &mut Cx, first: Load) {
        let mut next = Some(first);
        while let Some(load) = next.take() {
            let ticket = load.ticket;
            let sent = match &load.page {
                Some(group) => self.send_explore_page(&load.row, group.clone(), ticket),
                None => self.send_explore_expand(&load.row, ticket),
            };
            let Err(error) = sent else {
                break;
            };
            if let Some(pending) = self.explore_pending.take(ticket) {
                self.fail_explore_load(cx, pending, None, error);
            }
            next = self.explore_outbox.settled(ticket);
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
            |worker| {
                worker
                    .expand_explored(node, true, Some(ticket))
                    .map_err(String::from)
            },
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
            |worker| worker.page(node, group, ticket).map_err(String::from),
        )
    }

    pub(super) fn explore_retry(&mut self, cx: &mut Cx) {
        if let Some(row) = self.explore_failed.clone() {
            self.explore_seed_row(cx, row);
        }
    }

    pub(super) fn back_target(&mut self) -> Option<Row> {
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

    pub(super) fn reset_explorer(&mut self, cx: &mut Cx) {
        let interrupted = self.explore_pending.waiting_seed();
        self.clear_explorer_cache();
        self.explore_failed = interrupted;
        self.estate_reload_pending = false;
        self.clear_explore_selection(cx);
    }

    fn clear_explorer_cache(&mut self) {
        self.explore_find_at = None;
        self.expansion_error = None;
        self.explore = ExploreGraph::default();
        self.explore_rows.clear();
        self.explore_seed = None;
        self.explore_seed_rows.clear();
        self.explore_stack = None;
        self.explore_reframe = true;
        self.explore_pending.restart();
        self.explore_outbox.clear();
        self.map_history.clear();
    }

    pub(super) fn explore_reset(&mut self, cx: &mut Cx) {
        let Some(seed) = self.explore_seed.clone() else {
            return;
        };
        self.explore_pending.restart();
        self.explore_outbox.clear();
        self.explore_stack = None;
        self.expansion_error = None;
        self.explore.seed(&seed);
        self.map_history.clear();
        self.explore_reframe = true;
        self.explore_rows = self.explore_seed_rows.clone();
        self.prune_explore_rows();
        if let Some(row) = self.explore_rows.get(&seed.root).cloned() {
            self.explore_select_row(cx, row);
        }
        self.refresh(cx);
    }

    fn crumb_window(&self) -> Vec<String> {
        let trail = self.explore.trail();
        let start = trail.len().saturating_sub(CRUMBS);
        trail.iter().skip(start).cloned().collect()
    }

    pub(super) fn explore_crumb(&mut self, cx: &mut Cx, index: usize) {
        let window = self.crumb_window();
        if let Some(id) = window.get(index).cloned() {
            self.explore_select(cx, &id);
            self.explore_centre_selected(cx);
        }
    }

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
        if self
            .expansion_error
            .as_ref()
            .is_some_and(|error| !explore.contains(&error.target))
        {
            self.expansion_error = None;
        }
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

    pub(super) fn explore_selected_id(&self, cx: &mut Cx) -> Option<String> {
        if !self.explore_active() {
            return None;
        }
        let widget = self.ui.widget(cx, ids!(dag));
        let dag = widget.borrow::<DagView>()?;
        dag.selected_id().map(str::to_owned)
    }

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

    pub(super) fn sync_explore_controls(&mut self, cx: &mut Cx, marks: Option<&Marks>) {
        if self.topology_graph().is_some() {
            self.sync_explore_panel_visibility(cx);
            return;
        }
        let failed = self.explore.is_empty() && self.explore_failed.is_some();
        self.ui
            .widget(cx, ids!(explore_retry))
            .set_visible(cx, failed);
        let limit = if self.explore.is_empty() {
            None
        } else {
            canvas::limit_note(self.explore.node_count(), self.explore.held())
        };
        let status = if failed {
            "Relationships did not load. Retry seeds it again.".to_owned()
        } else if self.explore.is_empty() {
            String::new()
        } else {
            self.explore_status_text(cx, marks, limit)
        };
        let mut status_label = self.ui.label(cx, ids!(explore_status));
        status_label.set_text(cx, &status);
        if canvas::status_uses_warning(limit) {
            script_apply_eval!(cx, status_label, { draw_text +: { color: mod.tokens.warning } });
        } else {
            script_apply_eval!(cx, status_label, { draw_text +: { color: mod.tokens.text_secondary } });
        }
        let selected = self.selected_row(cx).map(|row| row.key);
        let pinned = match (marks, selected.as_deref()) {
            (Some(present_marks), Some(key)) => present_marks.pinned.contains(key),
            _ => false,
        };
        self.ui
            .button(cx, ids!(explore_pin))
            .set_text(cx, if pinned { "Unpin" } else { "Pin" });
        let window = self.crumb_window();
        let max = if window.len() == 1 && !self.compact_layout {
            64
        } else {
            CRUMB_CHARS
        };
        for (index, id) in CRUMB_IDS.iter().enumerate() {
            let button = self.ui.button(cx, id);
            match window.get(index) {
                Some(entry) => {
                    let name = self.explore.name(entry);
                    let label = cmdb_ui::naming::short_name(name, entry);
                    button.set_text(cx, &canvas::crumb_text(&label, max));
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

    fn sync_explore_panel_visibility(&self, cx: &mut Cx) {
        let available = self.explore_active() && !self.map_focus;
        self.ui
            .widget(cx, ids!(explore_panel_toggle))
            .set_visible(cx, available);
        self.ui
            .widget(cx, ids!(explore_panel))
            .set_visible(cx, available && self.explore_panel_open());
    }

    fn sync_explore_panel(&mut self, cx: &mut Cx, marks: Option<&Marks>) {
        self.sync_explore_panel_visibility(cx);
        if !self.explore_active() {
            return;
        }
        let selected_full = self.selected_row(cx);
        let selected = selected_full.as_ref().map(|row| row.key.clone());
        let expanded = match (marks, selected.as_deref()) {
            (Some(present_marks), Some(key)) => present_marks.expanded.contains(key),
            _ => false,
        };
        let rows: Vec<NeighbourRow> = selected
            .as_deref()
            .map_or_else(Vec::new, |key| self.explore.neighbour_rows(key));
        let identity = selected_full.as_ref().map(|row| {
            crate::explore::IdentityHeader::from_row(
                &row.name,
                &row.kind,
                &row.account,
                &row.region,
                &row.id,
            )
        });
        self.ui
            .widget(cx, ids!(identity_header))
            .set_visible(cx, identity.is_some());
        if let Some(present) = identity {
            self.ui
                .label(cx, ids!(identity_name))
                .set_text(cx, &present.title());
            self.ui
                .label(cx, ids!(identity_meta))
                .set_text(cx, &present.meta());
            self.ui
                .label(cx, ids!(identity_id))
                .set_text(cx, &present.id_line());
        }
        let note = match (selected.is_some(), expanded, rows.is_empty()) {
            (false, _, _) => "Select a resource to list its neighbours.".to_owned(),
            (true, false, _) => "Not expanded yet. Expand it to load its neighbours.".to_owned(),
            (true, true, true) => "No neighbours are loaded for this resource.".to_owned(),
            (true, true, false) => {
                let related = rows
                    .iter()
                    .fold(0_usize, |total, row| total.saturating_add(row.shown));
                let label = if related == 1 {
                    "relationship"
                } else {
                    "relationships"
                };
                format!("{related} {label} shown")
            }
        };
        let fold = |closed: bool| if closed { "▸" } else { "▾" };
        self.ui
            .button(cx, ids!(explore_neighbours_toggle))
            .set_text(
                cx,
                &format!(
                    "{} NEIGHBOUR GROUPS · {}",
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
        self.ui.button(cx, ids!(neighbour_add_all)).set_visible(
            cx,
            rows.iter().any(|row| {
                row.stack
                    .as_deref()
                    .is_some_and(|stack| !self.explore.page_refused(stack))
            }),
        );
        self.sync_neighbour_rows(cx, &rows);
        self.sync_explore_legend(cx);
        self.sync_edge_card(cx);
        self.sync_find_count(cx);
    }
    fn explore_status_text(
        &mut self,
        cx: &mut Cx,
        marks: Option<&Marks>,
        limit: Option<&str>,
    ) -> String {
        let mut totals: Totals = canvas::totals(&self.explore);
        if marks.is_some()
            && let Some(dag) = self.ui.widget(cx, ids!(dag)).borrow::<DagView>()
        {
            (totals.resources, totals.relationships) = dag.displayed_resources_and_links();
        }
        canvas::status_text(totals, self.explore.any_truncated(), limit)
    }
    fn sync_neighbour_rows(&mut self, cx: &mut Cx, rows: &[NeighbourRow]) {
        for (index, row_id) in NEIGHBOUR_ROW_IDS.iter().enumerate() {
            let row = rows.get(index);
            self.ui.widget(cx, row_id).set_visible(cx, row.is_some());
            let Some(present_row) = row else {
                continue;
            };
            let (Some(&relation), Some(&kind), Some(&count), Some(&add)) = (
                NEIGHBOUR_RELATION_IDS.get(index),
                NEIGHBOUR_KIND_IDS.get(index),
                NEIGHBOUR_COUNT_IDS.get(index),
                NEIGHBOUR_ADD_IDS.get(index),
            ) else {
                continue;
            };
            self.ui.label(cx, relation).set_text(
                cx,
                &format!("{} {}", present_row.arrow(), present_row.relation),
            );
            self.ui
                .label(cx, kind)
                .set_text(cx, &panel::kind_label(&present_row.kind));
            self.ui.label(cx, count).set_text(
                cx,
                &format!(
                    "{} of {}{}",
                    present_row.shown,
                    present_row.total,
                    if present_row.partial { "+" } else { "" }
                ),
            );
            let refused = present_row
                .stack
                .as_deref()
                .is_some_and(|stack| self.explore.page_refused(stack));
            let (text, enabled) = neighbour_add_control(refused, present_row.stack.is_some());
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
            let suffix = if more_groups == 1 { "group" } else { "groups" };
            self.ui
                .label(cx, ids!(neighbour_more))
                .set_text(cx, &format!("+ {more_groups} more {suffix}"));
        }
    }
    fn sync_explore_legend(&mut self, cx: &mut Cx) {
        let fold = |closed: bool| if closed { "▸" } else { "▾" };
        let legend = self.explore.legend();
        let kinds: Vec<LegendRow> = legend.kinds;
        let relations: Vec<LegendRow> = legend.relations;
        self.ui.button(cx, ids!(explore_legend_toggle)).set_text(
            cx,
            &format!(
                "{} LEGEND · {} · {}",
                fold(self.explore_legend_closed),
                cmdb_ui::naming::items(kinds.len(), "type", "types"),
                cmdb_ui::naming::items(relations.len(), "relation", "relations")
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
    }
    fn sync_edge_card(&mut self, cx: &mut Cx) {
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
    }

    fn sync_find_count(&self, cx: &mut Cx) {
        let count = if self.explore_find_query.trim().is_empty() {
            ""
        } else {
            match self.explore_find_matches().len() {
                0 => "No matches",
                1 => "1 match",
                n => &format!("{n} matches · Enter to cycle"),
            }
        };
        self.ui
            .label(cx, ids!(explore_find_count))
            .set_text(cx, count);
    }

    fn sync_kind_rows(&mut self, cx: &mut Cx, rows: &[LegendRow]) -> usize {
        for (index, row) in rows.iter().enumerate().take(LEGEND_ROWS) {
            self.ui
                .widget(cx, legend_id(&LEGEND_KIND_ROW_IDS, index))
                .set_visible(cx, true);
            let name = panel::kind_label(&row.name);
            let colour = badge_colour(&row.name);
            let mut swatch = self.ui.view(cx, legend_id(&LEGEND_SWATCH_IDS, index));
            script_apply_eval!(cx, swatch, { draw_bg +: { color: #(colour) } });
            let mut label = self.ui.label(cx, legend_id(&LEGEND_KIND_NAME_IDS, index));
            label.set_text(cx, &name);
            if row.hidden {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_faint } });
            } else {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_secondary } });
            }
            self.ui
                .label(cx, legend_id(&LEGEND_KIND_COUNT_IDS, index))
                .set_text(cx, &row.count.to_string());
            self.ui
                .button(cx, legend_id(&LEGEND_KIND_IDS, index))
                .set_text(cx, if row.hidden { "Show" } else { "Hide" });
        }
        for index in rows.len()..LEGEND_ROWS {
            self.ui
                .widget(cx, legend_id(&LEGEND_KIND_ROW_IDS, index))
                .set_visible(cx, false);
        }
        rows.len().saturating_sub(LEGEND_ROWS)
    }

    fn sync_relation_rows(&mut self, cx: &mut Cx, rows: &[LegendRow]) -> usize {
        for index in 0..LEGEND_ROWS {
            let row = rows.get(index);
            self.ui
                .widget(cx, legend_id(&LEGEND_RELATION_ROW_IDS, index))
                .set_visible(cx, row.is_some());
            let Some(present_row) = row else {
                continue;
            };
            let mut label = self
                .ui
                .label(cx, legend_id(&LEGEND_RELATION_NAME_IDS, index));
            label.set_text(cx, &present_row.name);
            if present_row.hidden {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_faint } });
            } else {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_secondary } });
            }
            self.ui
                .label(cx, legend_id(&LEGEND_RELATION_COUNT_IDS, index))
                .set_text(cx, &present_row.count.to_string());
            self.ui
                .button(cx, legend_id(&LEGEND_RELATION_IDS, index))
                .set_text(cx, if present_row.hidden { "Show" } else { "Hide" });
        }
        rows.len().saturating_sub(LEGEND_ROWS)
    }
}

fn neighbour_tip_request(
    cut: bool,
    text: &str,
    rect: impl FnOnce() -> Rect,
) -> crate::tips::TipRequest {
    match crate::tips::group_tip(cut, &[text]) {
        Some(tip) => crate::tips::TipRequest::Show {
            rect: rect(),
            text: tip,
            side: TooltipPosition::Left,
        },
        None => crate::tips::TipRequest::Hide,
    }
}
fn neighbour_add_control(refused: bool, stacked: bool) -> (&'static str, bool) {
    if refused {
        ("Limit", false)
    } else if stacked {
        ("Add", true)
    } else {
        ("Shown", false)
    }
}
