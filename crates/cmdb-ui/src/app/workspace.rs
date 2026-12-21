use super::*;
use crate::dag::estate::scope::{
    CHIP_SLOTS, clamp_page, page_count, page_label, page_services, scope_line, service_chips,
    swatch, toggle,
};
use crate::dag::estate::{EstateMap, EstateMapAction, EstateState, EstateTipAction};
use crate::data::Row;
use crate::investigate::InvestigationPanel;
use crate::operations::{OperationsAction, OperationsPanel};
use crate::overview::{OverviewAction, OverviewPanel};
use crate::topology_path::Endpoint;
use crate::workflows::{WorkflowAction, WorkflowPanel};
use inventory_read::model::GraphNode;

pub(super) const COMPACT_INSPECTOR_BREAKPOINT: f64 = 1_100.0;

/// Minimum widths of the facet rail and the inspector. These match the `min_vertical` floors
/// in the shell's splits (ui.rs).
pub(super) const RAIL_MIN_WIDTH: f64 = 150.0;
pub(super) const INSPECTOR_MIN_WIDTH: f64 = 220.0;

/// The most a side pane may take of the window's width.
pub(super) const PANE_MAX_SHARE: f64 = 0.4;

/// `width` held between a pane's minimum and its share of the window. Where the minimum is
/// larger than the share (a narrow window), the minimum wins.
pub(super) fn clamp_pane_width(width: f64, window: f64, minimum: f64) -> f64 {
    let ceiling = (window * PANE_MAX_SHARE).max(minimum);
    width.max(minimum).min(ceiling)
}

/// Each top-bar control with the view it opens and its widget path.
const TOP_CONTROLS: [(TopControl, ViewMode, &[LiveId]); 5] = [
    (TopControl::Inventory, ViewMode::Table, ids!(table_tab)),
    (TopControl::Estate, ViewMode::Estate, ids!(estate_tab)),
    (TopControl::Overview, ViewMode::Overview, ids!(overview_tab)),
    (TopControl::Ontology, ViewMode::Ontology, ids!(ontology_tab)),
    (
        TopControl::CollectionStatus,
        ViewMode::Fleet,
        ids!(collection_status),
    ),
];

/// Rail rows whose chip text the column may cut short, with the chip each row holds. A tip
/// opens on the right of the row.
const RAIL_TIPS: [(&[LiveId], &[LiveId]); 9] = [
    (ids!(account_option_0_row), ids!(prod_button)),
    (ids!(account_option_1_row), ids!(staging_button)),
    (ids!(account_option_2_row), ids!(sandbox_button)),
    (ids!(region_option_0_row), ids!(useast_button)),
    (ids!(region_option_1_row), ids!(euwest_button)),
    (ids!(kind_option_0_row), ids!(ec2_button)),
    (ids!(kind_option_1_row), ids!(s3_button)),
    (ids!(kind_option_2_row), ids!(rds_button)),
    (ids!(kind_option_3_row), ids!(lambda_button)),
];

/// Inspector values that the panel may cut short, each with the label that holds the text. A
/// tip opens on the left of the panel, which sits at the window's edge.
const INSPECTOR_TIPS: [(&[LiveId], &[LiveId]); 2] = [
    (ids!(detail_name_block), ids!(detail_name)),
    (ids!(detail_hash_block), ids!(detail_hash)),
];

/// Overview kind rows whose name the row may cut short, with the name each holds. A tip opens
/// on the right of the row and carries the full kind.
const OVERVIEW_KIND_TIPS: [(&[LiveId], &[LiveId]); 8] = [
    (ids!(overview_kind_0_row), ids!(overview_kind_0_name)),
    (ids!(overview_kind_1_row), ids!(overview_kind_1_name)),
    (ids!(overview_kind_2_row), ids!(overview_kind_2_name)),
    (ids!(overview_kind_3_row), ids!(overview_kind_3_name)),
    (ids!(overview_kind_4_row), ids!(overview_kind_4_name)),
    (ids!(overview_kind_5_row), ids!(overview_kind_5_name)),
    (ids!(overview_kind_6_row), ids!(overview_kind_6_name)),
    (ids!(overview_kind_7_row), ids!(overview_kind_7_name)),
];

/// The estate's service chips and their colour swatches, in rank order: chip `n` scopes the
/// map to the `n`th service by size.
const ESTATE_CHIPS: [(&[LiveId], &[LiveId]); CHIP_SLOTS] = [
    (ids!(estate_service_0), ids!(estate_swatch_0)),
    (ids!(estate_service_1), ids!(estate_swatch_1)),
    (ids!(estate_service_2), ids!(estate_swatch_2)),
    (ids!(estate_service_3), ids!(estate_swatch_3)),
    (ids!(estate_service_4), ids!(estate_swatch_4)),
    (ids!(estate_service_5), ids!(estate_swatch_5)),
    (ids!(estate_service_6), ids!(estate_swatch_6)),
    (ids!(estate_service_7), ids!(estate_swatch_7)),
    (ids!(estate_service_8), ids!(estate_swatch_8)),
    (ids!(estate_service_9), ids!(estate_swatch_9)),
    (ids!(estate_service_10), ids!(estate_swatch_10)),
    (ids!(estate_service_11), ids!(estate_swatch_11)),
];

/// A service chip's face: the selection token marks the scoped service, the resting face
/// marks every other one.
fn style_scope_chip(cx: &mut Cx, mut chip: ButtonRef, active: bool) {
    if active {
        script_apply_eval!(cx, chip, {
            draw_bg +: {
                color: mod.tokens.surface_selected, color_hover: mod.tokens.surface_selected,
                color_focus: mod.tokens.surface_selected,
                border_color: mod.tokens.selection, border_color_hover: mod.tokens.selection,
                border_color_focus: mod.tokens.selection
            }
            draw_text +: {color: mod.tokens.text_strong, color_focus: mod.tokens.text_strong}
        });
    } else {
        script_apply_eval!(cx, chip, {
            draw_bg +: {
                color: mod.tokens.surface, color_hover: mod.tokens.surface_raised,
                color_focus: mod.tokens.surface,
                border_color: mod.tokens.border_subtle, border_color_hover: mod.tokens.border_strong,
                border_color_focus: mod.tokens.border_subtle
            }
            draw_text +: {color: mod.tokens.text_secondary, color_focus: mod.tokens.text_secondary}
        });
    }
}

/// The full scope and meta line of a collection status row when either is cut short.
fn operations_row_tip(cx: &mut Cx, item: &WidgetRef) -> Option<String> {
    let labels = [
        item.label(cx, ids!(scope_title)),
        item.label(cx, ids!(scope_meta)),
    ];
    let mut any_cut = false;
    for label in &labels {
        any_cut |= crate::tips::label_is_cut_short(cx, label);
    }
    let texts: Vec<String> = labels.iter().map(|label| label.text()).collect();
    let lines: Vec<&str> = texts.iter().map(String::as_str).collect();
    crate::tips::group_tip(any_cut, &lines)
}

/// The request for a hovered row: its text beside the row when the text is cut short.
fn tip_for(cx: &Cx, row: &ViewRef, text: &str, cut: bool, side: TooltipPosition) -> TipRequest {
    match crate::tips::group_tip(cut, &[text]) {
        Some(tip) => TipRequest::Show {
            rect: row.area().rect(cx),
            text: tip,
            side,
        },
        None => TipRequest::Hide,
    }
}

/// The top-bar control that marks where the operator is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TopControl {
    Inventory,
    Estate,
    Overview,
    Ontology,
    CollectionStatus,
}

/// Graph, Investigation and Saved are reached from inside the inventory, so
/// they keep the Inventory control marked.
pub(super) fn active_top_control(mode: ViewMode) -> TopControl {
    match mode {
        ViewMode::Table | ViewMode::Graph | ViewMode::Investigation | ViewMode::Saved => {
            TopControl::Inventory
        }
        ViewMode::Estate => TopControl::Estate,
        ViewMode::Overview => TopControl::Overview,
        ViewMode::Ontology => TopControl::Ontology,
        ViewMode::Fleet => TopControl::CollectionStatus,
    }
}

/// Whether `control` is the marked control for `mode`; the styling loop uses this.
pub(super) fn is_active(control: TopControl, mode: ViewMode) -> bool {
    active_top_control(mode) == control
}

/// The key hints belong to the inventory table, where Alt arrows move the selection.
pub(super) fn key_hint_visible(mode: ViewMode) -> bool {
    mode == ViewMode::Table
}

impl App {
    pub(super) fn topology_graph(&self) -> Option<&crate::data::Graph> {
        if self.topology_overlay_hidden {
            return None;
        }
        self.topology_impact
            .graph()
            .or_else(|| self.topology_path.graph())
    }

    pub(super) fn sync_workspace(&mut self, cx: &mut Cx) {
        let graph = self.view_mode == ViewMode::Graph;
        let focused = graph && self.map_focus;
        let state = (
            self.view_mode,
            self.map_focus,
            self.compact_layout,
            self.compact_inspector_open,
        );
        if self.workspace_chrome_state == Some(state) {
            return;
        }
        self.workspace_chrome_state = Some(state);
        for (pane, visible) in [
            (
                ids!(inventory_workspace),
                matches!(
                    self.view_mode,
                    ViewMode::Table | ViewMode::Graph | ViewMode::Estate
                ),
            ),
            (ids!(ops_workspace), self.view_mode == ViewMode::Fleet),
            (
                ids!(overview_workspace),
                self.view_mode == ViewMode::Overview,
            ),
            (
                ids!(investigation_workspace),
                self.view_mode == ViewMode::Investigation,
            ),
            (ids!(saved_workspace), self.view_mode == ViewMode::Saved),
            (
                ids!(ontology_workspace),
                self.view_mode == ViewMode::Ontology,
            ),
        ] {
            self.ui.widget(cx, pane).set_visible(cx, visible);
        }
        self.ui
            .widget(cx, ids!(saved_views))
            .set_visible(cx, self.view_mode == ViewMode::Table);
        // Export sits beside Refresh only where the table is shown in full.
        self.ui.button(cx, ids!(export_csv)).set_visible(
            cx,
            self.view_mode == ViewMode::Table && !self.compact_layout,
        );
        for (control, _, id) in TOP_CONTROLS {
            let tab = self.ui.button(cx, id);
            if is_active(control, self.view_mode) {
                highlight_tab(cx, tab);
            } else {
                dim_tab(cx, tab);
            }
        }
        self.ui
            .widget(cx, ids!(key_hint))
            .set_visible(cx, key_hint_visible(self.view_mode));
        self.ui.button(cx, ids!(map_focus)).set_text(
            cx,
            if focused {
                "Exit map focus"
            } else {
                "Map focus"
            },
        );
        let inventory_view = matches!(
            self.view_mode,
            ViewMode::Table | ViewMode::Graph | ViewMode::Estate
        );
        let rail_shown = !focused
            && self.view_mode != ViewMode::Estate
            && !(self.compact_layout && self.compact_inspector_open);
        let inspector_shown = !focused && (!self.compact_layout || self.compact_inspector_open);
        self.ui
            .widget(cx, ids!(facet_rail))
            .set_visible(cx, rail_shown);
        self.ui
            .widget(cx, ids!(inspector_rail))
            .set_visible(cx, inspector_shown);
        // A hidden rail folds its split pane away, so the centre takes the room and the
        // bar does not keep a gap for it.
        self.fold_rail_panes(cx, rail_shown, inspector_shown);
        let details_toggle = self.ui.button(cx, ids!(details_toggle));
        details_toggle.set_visible(cx, inventory_view && self.compact_layout && !focused);
        details_toggle.set_text(
            cx,
            if self.compact_inspector_open {
                "Close details"
            } else {
                "Details"
            },
        );
        self.ui
            .widget(cx, ids!(analysis_strip))
            .set_visible(cx, !focused);
    }

    /// Holds the facet rail and the inspector between their minimums and 40 per cent of the
    /// window, after a bar moves or the window is resized. Nothing is written when the width
    /// is already inside the range, so the bar is never pushed while it is at rest.
    pub(super) fn hold_pane_widths(&self, cx: &mut Cx) {
        if self.window_width <= 0.0 {
            return;
        }
        let rail = self.ui.splitter(cx, ids!(rail_split));
        if let Some(SplitterAlign::FromA(width)) = rail.align() {
            let held = clamp_pane_width(width, self.window_width, RAIL_MIN_WIDTH);
            if held != width {
                rail.set_align(cx, SplitterAlign::FromA(held));
            }
        }
        let inspector = self.ui.splitter(cx, ids!(inspector_split));
        if let Some(SplitterAlign::FromB(width)) = inspector.align() {
            let held = clamp_pane_width(width, self.window_width, INSPECTOR_MIN_WIDTH);
            if held != width {
                inspector.set_align(cx, SplitterAlign::FromB(held));
            }
        }
    }

    /// Folds the facet rail's split pane (A) or the inspector's (B) when that rail is
    /// hidden, and opens them again when it is shown.
    fn fold_rail_panes(&self, cx: &mut Cx, rail_shown: bool, inspector_shown: bool) {
        let rail_fold = if rail_shown {
            SplitterCollapse::None
        } else {
            SplitterCollapse::A
        };
        let inspector_fold = if inspector_shown {
            SplitterCollapse::None
        } else {
            SplitterCollapse::B
        };
        if let Some(mut split) = self
            .ui
            .widget(cx, ids!(rail_split))
            .borrow_mut::<Splitter>()
        {
            split.set_collapse(cx, rail_fold);
        }
        if let Some(mut split) = self
            .ui
            .widget(cx, ids!(inspector_split))
            .borrow_mut::<Splitter>()
        {
            split.set_collapse(cx, inspector_fold);
        }
    }

    /// Opens the shared tip over a rail row or an inspector value whose text may be cut short,
    /// and closes it when the pointer leaves.
    fn handle_hover_tips(&mut self, cx: &mut Cx, actions: &Actions) {
        for (row_id, chip_id) in RAIL_TIPS {
            let row = self.ui.view(cx, row_id);
            let request = if row.finger_hover_in(actions).is_some() {
                let chip = self.ui.button(cx, chip_id);
                let cut = crate::tips::chip_is_cut_short(cx, &chip);
                tip_for(cx, &row, &chip.text(), cut, TooltipPosition::Right)
            } else if row.finger_hover_out(actions).is_some() {
                TipRequest::Hide
            } else {
                continue;
            };
            self.apply_tip(cx, request);
        }
        self.hover_label_tips(cx, actions, &INSPECTOR_TIPS, TooltipPosition::Left);
        self.hover_label_tips(cx, actions, &OVERVIEW_KIND_TIPS, TooltipPosition::Right);
    }

    /// Opens the shared tip over each row in `pairs` whose label is cut short, and closes it
    /// when the pointer leaves the row.
    fn hover_label_tips(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        pairs: &[(&[LiveId], &[LiveId])],
        side: TooltipPosition,
    ) {
        for &(row_id, label_id) in pairs {
            let row = self.ui.view(cx, row_id);
            let request = if row.finger_hover_in(actions).is_some() {
                let label = self.ui.label(cx, label_id);
                let cut = crate::tips::label_is_cut_short(cx, &label);
                tip_for(cx, &row, &label.text(), cut, side)
            } else if row.finger_hover_out(actions).is_some() {
                TipRequest::Hide
            } else {
                continue;
            };
            self.apply_tip(cx, request);
        }
    }

    /// Hover tips for collection status rows: a row whose scope or meta line is cut short
    /// shows both lines while the pointer is over it.
    fn handle_operations_tips(&mut self, cx: &mut Cx, actions: &Actions) {
        let list = self.ui.portal_list(cx, ids!(queue));
        let mut requests = Vec::new();
        for (_, item) in list.items_with_actions(actions) {
            let card = item.view(cx, ids!(scope_card));
            if card.finger_hover_in(actions).is_some() {
                requests.push(match operations_row_tip(cx, &item) {
                    Some(text) => TipRequest::Show {
                        rect: card.area().rect(cx),
                        text,
                        side: TooltipPosition::Bottom,
                    },
                    None => TipRequest::Hide,
                });
            } else if card.finger_hover_out(actions).is_some() {
                requests.push(TipRequest::Hide);
            }
        }
        for request in requests {
            self.apply_tip(cx, request);
        }
    }

    pub(super) fn handle_workspace_navigation(&mut self, cx: &mut Cx, actions: &Actions) {
        self.handle_hover_tips(cx, actions);
        self.handle_operations_tips(cx, actions);
        self.hold_pane_widths(cx);
        if self.ui.button(cx, ids!(details_toggle)).clicked(actions) {
            self.compact_inspector_open = !self.compact_inspector_open;
            self.workspace_chrome_state = None;
            self.sync_workspace(cx);
        }
        if let Some((_, mode, _)) = TOP_CONTROLS
            .into_iter()
            .find(|(_, _, id)| self.ui.button(cx, id).clicked(actions))
        {
            self.set_view_mode(cx, mode);
        } else if self.ui.button(cx, ids!(saved_views)).clicked(actions) {
            self.set_view_mode(cx, ViewMode::Saved);
        }
        if self.view_mode == ViewMode::Graph && self.ui.button(cx, ids!(map_focus)).clicked(actions)
        {
            self.map_focus = !self.map_focus;
            self.sync_view(cx);
            if let Some(mut dag) = self
                .ui
                .widget(cx, ids!(dag))
                .borrow_mut::<crate::dag::widget::DagView>()
            {
                dag.fit_after_resize(cx);
            }
        }
        if self
            .ui
            .button(cx, ids!(inspect_configuration))
            .clicked(actions)
        {
            self.investigation_override = None;
            self.set_view_mode(cx, ViewMode::Investigation);
        }
    }

    pub(super) fn focus_resource_search(&mut self, cx: &mut Cx) {
        let revealing_inventory = self.view_mode != ViewMode::Table;
        self.set_view_mode(cx, ViewMode::Table);
        if revealing_inventory {
            self.focus_search_after_draw = true;
            self.ui.redraw(cx);
        } else {
            self.focus_search_input(cx);
        }
    }

    pub(super) fn focus_search_input(&self, cx: &mut Cx) {
        if let Some(mut input) = self.ui.text_input(cx, ids!(search_input)).borrow_mut() {
            input.take_key_focus(cx);
            input.select_all(cx);
        }
    }

    pub(super) fn selected_row(&self, cx: &mut Cx) -> Option<Row> {
        self.table(cx).borrow::<ResourceTable>()?.selected_row()
    }

    pub(super) fn set_workspace_source(&self, cx: &mut Cx, config: &crate::worker::WorkerConfig) {
        if let Some(mut panel) = self
            .ui
            .widget(cx, ids!(ops_panel))
            .borrow_mut::<OperationsPanel>()
        {
            panel.set_database(cx, config.database.as_deref());
        }
        if let Some(mut panel) = self
            .ui
            .widget(cx, ids!(investigation_panel))
            .borrow_mut::<InvestigationPanel>()
        {
            panel.set_source(cx, config.database.as_deref(), config.portable.as_ref());
        }
    }

    pub(super) fn should_refresh_record(&self) -> bool {
        self.view_mode == ViewMode::Investigation
            && self
                .worker_config
                .as_ref()
                .is_some_and(|config| config.portable.is_some())
    }

    pub(super) fn activate_workspace(&mut self, cx: &mut Cx, refresh_record: bool) {
        match self.view_mode {
            ViewMode::Fleet => {
                if let Some(mut panel) = self
                    .ui
                    .widget(cx, ids!(ops_panel))
                    .borrow_mut::<OperationsPanel>()
                {
                    panel.activate(cx);
                }
            }
            ViewMode::Investigation => {
                let node = self
                    .investigation_override
                    .as_ref()
                    .map(|bookmark| GraphNode {
                        account: bookmark.account.clone(),
                        region: bookmark.region.clone(),
                        kind: bookmark.kind.clone(),
                        id: bookmark.id.clone(),
                    })
                    .or_else(|| self.selected_row(cx).map(|row| Endpoint::from(row).node));
                if let Some(mut panel) = self
                    .ui
                    .widget(cx, ids!(investigation_panel))
                    .borrow_mut::<InvestigationPanel>()
                {
                    if refresh_record {
                        panel.reload_resource(cx, node);
                    } else {
                        panel.set_resource(cx, node);
                    }
                }
            }
            ViewMode::Saved => {
                let filter = self.filter(cx);
                let row = self.selected_row(cx);
                if let Some(mut panel) = self
                    .ui
                    .widget(cx, ids!(saved_panel))
                    .borrow_mut::<WorkflowPanel>()
                {
                    panel.sync(cx, &filter, row.as_ref());
                }
            }
            ViewMode::Estate => self.sync_estate_map(cx),
            ViewMode::Overview => self.activate_overview(cx),
            ViewMode::Ontology => self.activate_ontology(cx),
            ViewMode::Graph | ViewMode::Table => {}
        }
    }

    pub(super) fn poll_workspace(&mut self, cx: &mut Cx) {
        if let Some(mut panel) = self
            .ui
            .widget(cx, ids!(ops_panel))
            .borrow_mut::<OperationsPanel>()
        {
            panel.poll(cx);
        }
        self.sync_overview_isolated(cx);
        let path_completed = self.topology_path.poll();
        let impact_completed = self.topology_impact.poll();
        if path_completed {
            self.launch_comparison_path();
        }
        if (path_completed || impact_completed) && self.view_mode == ViewMode::Graph {
            self.sync_view(cx);
        }
        if self.view_mode == ViewMode::Investigation
            && let Some(mut panel) = self
                .ui
                .widget(cx, ids!(investigation_panel))
                .borrow_mut::<InvestigationPanel>()
        {
            panel.poll(cx);
            let delta = match (self.investigation_override.as_ref(), panel.current_record()) {
                (None, _) => String::new(),
                (Some(_), None) => "Bookmark baseline · waiting for the current record".to_owned(),
                (Some(bookmark), Some(current)) => {
                    if bookmark.identity()
                        != (
                            current.account.as_str(),
                            current.region.as_str(),
                            current.kind.as_str(),
                            current.id.as_str(),
                        )
                    {
                        String::new()
                    } else {
                        let hash = match bookmark.content_hash.as_deref() {
                            Some(hash) if hash == current.content_hash => {
                                "configuration hash matches"
                            }
                            Some(_) => "configuration hash changed",
                            None => "bookmark has no configuration hash",
                        };
                        let mut differences = vec![hash.to_owned()];
                        if let Some(bytes) = bookmark.record_bytes
                            && bytes != current.record_bytes
                        {
                            differences.push(format!(
                                "record size {bytes} → {} bytes",
                                current.record_bytes
                            ));
                        }
                        if let Some(changed) = bookmark.last_changed_ms
                            && changed != current.last_changed_ms
                        {
                            differences.push("last changed time differs".to_owned());
                        }
                        format!("Compared with bookmark · {}", differences.join(" · "))
                    }
                }
            };
            panel.set_baseline_delta(cx, &delta);
        }
    }

    pub(super) fn handle_workspace_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        match self.view_mode {
            ViewMode::Fleet => self.handle_fleet_actions(cx, actions),
            ViewMode::Saved => self.handle_saved_actions(cx, actions),
            ViewMode::Graph => {
                self.handle_path_actions(cx, actions);
                self.handle_impact_actions(cx, actions);
            }
            ViewMode::Investigation => self.open_comparison_path(cx, actions),
            ViewMode::Estate => self.handle_estate_actions(cx, actions),
            ViewMode::Overview => self.handle_overview_actions(cx, actions),
            ViewMode::Table => self.handle_table_export(cx, actions),
            ViewMode::Ontology => self.handle_ontology_actions(cx, actions),
        }
    }

    fn handle_table_export(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(export_csv)).clicked(actions) {
            self.export_table_csv(cx);
        }
    }

    /// Copies the loaded rows, filtered and in display order, as CSV, bounded
    /// like the TSV export: at most 5,000 rows and 2 MiB.
    pub(super) fn export_table_csv(&mut self, cx: &mut Cx) {
        const MAX_CSV_ROWS: usize = 5_000;
        const MAX_CSV_BYTES: usize = 2_097_152;
        let table = self.table(cx);
        let Some(mut table) = table.borrow_mut::<ResourceTable>() else {
            return;
        };
        let total = table.visible_len();
        let (csv, count) =
            crate::table::rows_to_csv(table.display_rows(), MAX_CSV_ROWS, MAX_CSV_BYTES);
        let message = if count == 0 {
            "There are no loaded resources to copy".to_owned()
        } else {
            cx.copy_to_clipboard(&csv);
            crate::table::copy_status(count, total)
        };
        table.set_status_note(Some(message));
        drop(table);
        self.refresh(cx);
    }

    /// Title and pane of the inventory workspace for the current mode: the
    /// table, the topology canvas or the estate map, each with only the
    /// toolbar controls that act on it.
    pub(super) fn sync_panes(&mut self, cx: &mut Cx) {
        let mode = self.view_mode;
        let estate = mode == ViewMode::Estate;
        self.ui.label(cx, ids!(inventory_workspace_title)).set_text(
            cx,
            match mode {
                ViewMode::Graph => "Relationships",
                ViewMode::Estate => "Estate",
                _ => "Inventory",
            },
        );
        self.ui
            .view(cx, ids!(table_pane))
            .set_visible(cx, mode == ViewMode::Table && !self.sql_action.is_open());
        self.ui
            .view(cx, ids!(sql_panel))
            .set_visible(cx, mode == ViewMode::Table && self.sql_action.is_open());
        self.ui
            .view(cx, ids!(graph_pane))
            .set_visible(cx, mode == ViewMode::Graph);
        // Leaving the map takes its tip down with it.
        let leaving_estate = self.ui.view(cx, ids!(estate_pane)).visible() && !estate;
        self.ui.view(cx, ids!(estate_pane)).set_visible(cx, estate);
        if leaving_estate {
            self.apply_tip(cx, TipRequest::Hide);
        }
        for (id, visible) in [
            (ids!(table_status), !estate),
            (ids!(inventory_header_spacer), !estate),
            (ids!(search_input), !estate),
            (ids!(open_resource_graph), !estate),
            (ids!(estate_status), estate),
            (ids!(estate_open), estate),
            (ids!(estate_fit), estate),
        ] {
            self.ui.widget(cx, id).set_visible(cx, visible);
        }
        if estate {
            self.sync_estate_map(cx);
        } else {
            self.ui
                .button(cx, ids!(refresh_button))
                .set_visible(cx, true);
        }
    }

    /// Hand the loaded estate and the current selection to the estate map
    /// and summarise it in the toolbar.
    pub(super) fn sync_estate_map(&mut self, cx: &mut Cx) {
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        let table = self.table(cx);
        let (Some(mut map), Some(table)) = (
            canvas.borrow_mut::<EstateMap>(),
            table.borrow::<ResourceTable>(),
        ) else {
            return;
        };
        // A failed connection read still leaves the resources worth drawing;
        // only a load that produced none at all is a failure to show.
        let connections_error = table.estate_error();
        let inventory_error = table.inventory_error();
        let error = inventory_error.or(connections_error);
        let state = match error {
            Some(error)
                if table.estate().nodes.is_empty()
                    && (table.estate().unclassified > 0 || table.estate().unreadable > 0) =>
            {
                EstateState::FailedWithUnverified {
                    error,
                    unknown: table.estate().unclassified,
                    unreadable: table.estate().unreadable,
                }
            }
            Some(error) if table.estate().nodes.is_empty() => EstateState::Failed(error),
            Some(_) => EstateState::Ready,
            None if table.estate_loaded()
                && (table.estate().unclassified > 0 || table.estate().unreadable > 0) =>
            {
                EstateState::ReadyWithUnverified {
                    unknown: table.estate().unclassified,
                    unreadable: table.estate().unreadable,
                }
            }
            None if table.estate_loaded() => EstateState::Ready,
            None => EstateState::Loading,
        };
        let ready = matches!(
            state,
            EstateState::Ready | EstateState::ReadyWithUnverified { .. }
        );
        map.set_estate(cx, table.estate(), state);
        // After a refresh the row shows the page holding the scoped service.
        map.reveal_scope();
        let selected = table.selected_row().map(|row| row.key);
        map.select_key(cx, selected.as_deref());
        let mut status = if matches!(state, EstateState::FailedWithUnverified { .. })
            || (matches!(state, EstateState::Failed(_)) && table.estate().excluded > 0)
        {
            map.message().to_owned()
        } else if ready {
            let mut status = estate_status(
                map.model(),
                table.estate(),
                table.estate().edges_truncated || connections_error.is_some(),
            );
            if table.estate().excluded > 0 {
                status.push_str(&format!(" · {} excluded", table.estate().excluded));
            }
            if table.estate().unclassified > 0 || table.estate().unreadable > 0 {
                status.push_str(&format!(
                    " · {} unknown · {} unreadable",
                    table.estate().unclassified,
                    table.estate().unreadable,
                ));
            }
            status
        } else if inventory_error.is_some() {
            String::from("Couldn't load estate")
        } else if connections_error.is_some() {
            String::from("Deployment unavailable")
        } else {
            String::new()
        };
        if ready && inventory_error.is_some() {
            status.push_str(" · refresh failed; showing last loaded map");
        }
        let can_retry = inventory_error.is_some();
        let has_selection = map.selected_key().is_some();
        drop(map);
        drop(table);
        self.ui.label(cx, ids!(estate_status)).set_text(cx, &status);
        if self.view_mode == ViewMode::Estate {
            self.ui
                .button(cx, ids!(refresh_button))
                .set_visible(cx, can_retry);
        }
        self.ui
            .button(cx, ids!(estate_open))
            .set_enabled(cx, has_selection);
        self.ui.button(cx, ids!(estate_fit)).set_enabled(cx, ready);
        self.sync_estate_scope(cx);
    }

    /// The scope line, the service chips of the shown page (name, count, swatch, scoped face)
    /// and the pager, from the map's services, its scope and its chip page.
    fn sync_estate_scope(&mut self, cx: &mut Cx) {
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        let Some(map) = canvas.borrow::<EstateMap>() else {
            return;
        };
        let services = map.services().to_vec();
        let scope = map.scope().map(str::to_owned);
        let page = map.chip_page();
        drop(map);
        let shown = page_services(&services, page);
        let chips = service_chips(shown);
        self.ui
            .label(cx, ids!(estate_scope))
            .set_text(cx, &scope_line(scope.as_deref()));
        for (index, (chip_id, swatch_id)) in ESTATE_CHIPS.iter().enumerate() {
            let chip = chips.get(index);
            let mut dot = self.ui.view(cx, swatch_id);
            dot.set_visible(cx, chip.is_some());
            if let Some(chip) = chip {
                let [r, g, b] = swatch(chip.color);
                let fill = vec4(r, g, b, 1.0);
                script_apply_eval!(cx, dot, {draw_bg +: {color: #(fill)}});
            }
            let button = self.ui.button(cx, chip_id);
            button.set_visible(cx, chip.is_some());
            if let Some(chip) = chip {
                button.set_text(cx, &chip.text);
                let active = scope.as_deref() == shown.get(index).map(|s| s.name.as_str());
                style_scope_chip(cx, button, active);
            }
        }
        self.sync_estate_pager(cx, services.len(), page);
    }

    /// The pager under the chips: hidden when everything fits on one page, otherwise the page
    /// label and the previous and next buttons, disabled at the ends.
    fn sync_estate_pager(&mut self, cx: &mut Cx, total: usize, page: usize) {
        let pages = page_count(total);
        let page = clamp_page(total, page);
        let paged = pages > 1;
        let label = self.ui.label(cx, ids!(estate_service_page));
        label.set_visible(cx, paged);
        // The label is empty on one page, so the hidden pager reads as no text.
        label.set_text(
            cx,
            &if paged {
                page_label(total, page)
            } else {
                String::new()
            },
        );
        let prev = self.ui.button(cx, ids!(estate_service_prev));
        prev.set_visible(cx, paged);
        prev.set_enabled(cx, page > 0);
        let next = self.ui.button(cx, ids!(estate_service_next));
        next.set_visible(cx, paged);
        next.set_enabled(cx, page.saturating_add(1) < pages);
    }

    fn handle_estate_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        if self.ui.button(cx, ids!(estate_fit)).clicked(actions)
            && let Some(mut map) = canvas.borrow_mut::<EstateMap>()
        {
            map.fit(cx);
        }
        self.handle_estate_scope(cx, actions);
        self.handle_estate_tips(cx, actions, canvas.widget_uid());
        self.handle_estate_service_tips(cx, actions);
        if self.ui.button(cx, ids!(estate_open)).clicked(actions) {
            // The same path as the inspector's Relationships button: select the
            // resource, then open the explorer seeded from the selection.
            let selected = canvas
                .borrow::<EstateMap>()
                .and_then(|map| map.selected_key().map(str::to_owned));
            self.open_estate_relationships(cx, selected);
            return;
        }
        let picked = actions
            .filter_widget_actions(canvas.widget_uid())
            .find_map(|action| action.action.downcast_ref::<EstateMapAction>().cloned());
        let Some(EstateMapAction { key, open }) = picked else {
            return;
        };
        let Some(key) = key else {
            // Clear both selections so the map ring and resource action follow.
            let changed = !open
                && self
                    .table(cx)
                    .borrow_mut::<ResourceTable>()
                    .is_some_and(|mut table| table.clear_selection(cx));
            if changed {
                let result = self
                    .worker
                    .as_ref()
                    .map_or(Ok(()), crate::worker::DataWorker::invalidate_graph);
                if let Err(error) = result {
                    self.apply_graph_event(cx, crate::data::Graph::default(), Some(error));
                }
                self.refresh(cx);
            }
            if !open {
                self.sync_estate_map(cx);
            }
            return;
        };
        let row = self.estate_row(cx, &key);
        let Some(row) = row else {
            return;
        };
        if open {
            self.request_graph_selection(cx, row);
            self.topology_path.invalidate_result();
            self.topology_impact.invalidate_result();
            self.topology_overlay_hidden = true;
            self.comparison_path_queued = false;
            self.set_view_mode(cx, ViewMode::Graph);
            self.sync_view(cx);
        } else {
            self.request_selection(cx, row);
        }
    }

    /// Clicking a service chip scopes the map to that service; clicking the scoped chip clears
    /// it. The pager moves the chip page, which does not change the scope.
    fn handle_estate_scope(&mut self, cx: &mut Cx, actions: &Actions) {
        let forward = self
            .ui
            .button(cx, ids!(estate_service_next))
            .clicked(actions);
        let backward = self
            .ui
            .button(cx, ids!(estate_service_prev))
            .clicked(actions);
        if forward || backward {
            let canvas = self.ui.widget(cx, ids!(estate_canvas));
            if let Some(mut map) = canvas.borrow_mut::<EstateMap>() {
                let page = map.chip_page();
                let page = if forward {
                    page.saturating_add(1)
                } else {
                    page.saturating_sub(1)
                };
                map.set_chip_page(page);
            }
            self.sync_estate_scope(cx);
            return;
        }
        let mut clicked = None;
        for (index, (chip_id, _)) in ESTATE_CHIPS.iter().enumerate() {
            if self.ui.button(cx, chip_id).clicked(actions) {
                clicked = Some(index);
                break;
            }
        }
        let Some(index) = clicked else {
            return;
        };
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        let next = {
            let Some(map) = canvas.borrow::<EstateMap>() else {
                return;
            };
            let shown = page_services(map.services(), map.chip_page());
            let Some(service) = shown.get(index) else {
                return;
            };
            toggle(map.scope(), &service.name)
        };
        if let Some(mut map) = canvas.borrow_mut::<EstateMap>() {
            map.set_scope(cx, next.as_deref());
        }
        self.sync_estate_scope(cx);
    }

    fn handle_estate_service_tips(&mut self, cx: &mut Cx, actions: &Actions) {
        for (index, (chip_id, _)) in ESTATE_CHIPS.iter().enumerate() {
            let chip = self.ui.button(cx, chip_id);
            let view = self.ui.view(cx, chip_id);
            let request = if view.finger_hover_in(actions).is_some() {
                let Some(text) = self.estate_service_explanation(cx, index) else {
                    continue;
                };
                TipRequest::Show {
                    rect: chip.area().rect(cx),
                    text,
                    side: TooltipPosition::Right,
                }
            } else if view.finger_hover_out(actions).is_some() {
                TipRequest::Hide
            } else {
                continue;
            };
            self.apply_tip(cx, request);
        }
    }

    fn estate_service_explanation(&self, cx: &mut Cx, index: usize) -> Option<String> {
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        let map = canvas.borrow::<EstateMap>()?;
        let service = page_services(map.services(), map.chip_page()).get(index)?;
        let mut text = format!(
            "{} · {} deployed · {} excluded · {} unknown · {} unreadable",
            service.name, service.count, service.excluded, service.unknown, service.unreadable,
        );
        for explanation in &service.explanations {
            text.push('\n');
            text.push_str(explanation);
        }
        let omitted = service
            .excluded
            .saturating_add(service.unknown)
            .saturating_add(service.unreadable)
            .saturating_sub(service.explanations.len());
        if omitted > 0 {
            text.push_str(&format!("\n… {omitted} more records"));
        }
        Some(text)
    }
    /// Shows or hides the map's dot tip in the shared callout.
    fn handle_estate_tips(&mut self, cx: &mut Cx, actions: &Actions, canvas: WidgetUid) {
        let requests: Vec<TipRequest> = actions
            .filter_widget_actions(canvas)
            .filter_map(|action| action.action.downcast_ref::<EstateTipAction>().cloned())
            .map(|action| match action {
                EstateTipAction::Show { rect, text } => TipRequest::Show {
                    rect,
                    text,
                    side: TooltipPosition::Right,
                },
                EstateTipAction::Hide => TipRequest::Hide,
            })
            .collect();
        for request in requests {
            self.apply_tip(cx, request);
        }
    }

    /// Selects the estate resource `key` in the inventory and opens the explorer from it.
    fn open_estate_relationships(&mut self, cx: &mut Cx, key: Option<String>) {
        let Some(row) = key.and_then(|key| self.estate_row(cx, &key)) else {
            return;
        };
        self.request_selection(cx, row);
        self.open_relationships(cx);
    }

    /// The estate resource with `key`, if the estate holds it.
    fn estate_row(&mut self, cx: &mut Cx, key: &str) -> Option<Row> {
        self.table(cx).borrow::<ResourceTable>().and_then(|table| {
            table
                .estate()
                .nodes
                .iter()
                .find(|row| row.key == key)
                .cloned()
        })
    }
}

/// `148 resources · 212 connections · 9 groups`, the estate at a glance.
fn estate_status(
    model: &crate::dag::estate::model::EstateModel,
    estate: &crate::data::Estate,
    truncated: bool,
) -> String {
    let layout = model.layout();
    let plural = |count: usize, one: &str, many: &str| {
        format!("{count} {}", if count == 1 { one } else { many })
    };
    let mut parts = if layout.node_count() == 0 {
        vec!["No deployed resources verified in this snapshot".to_owned()]
    } else {
        vec![plural(layout.node_count(), "resource", "resources")]
    };
    if estate.nodes.is_empty() && (estate.unclassified > 0 || estate.unreadable > 0) {
        parts = vec![format!(
            "No deployed resources verified in this snapshot · {} unknown · {} unreadable",
            estate.unclassified, estate.unreadable,
        )];
    }
    parts.extend([
        plural(layout.edges().len(), "connection", "connections"),
        plural(layout.connected_groups(), "group", "groups"),
    ]);
    if truncated {
        parts.push("connections incomplete".to_owned());
    }
    if layout.dropped_nodes() > 0 {
        parts.push(format!("{} not drawn", layout.dropped_nodes()));
    }
    parts.join(" · ")
}

impl App {
    fn open_comparison_path(&mut self, cx: &mut Cx, actions: &Actions) {
        if !self.ui.button(cx, ids!(trace_comparison)).clicked(actions) {
            return;
        }
        let endpoints = self
            .ui
            .widget(cx, ids!(investigation_panel))
            .borrow::<InvestigationPanel>()
            .and_then(|panel| {
                let endpoint = |record: &crate::investigate::InvestigationRecord| Endpoint {
                    title: record.name.as_deref().unwrap_or(&record.id).to_owned(),
                    node: GraphNode {
                        account: record.account.clone(),
                        region: record.region.clone(),
                        kind: record.kind.clone(),
                        id: record.id.clone(),
                    },
                };
                Some((
                    endpoint(panel.pinned_record()?),
                    endpoint(panel.current_record()?),
                ))
            });
        let Some((start, target)) = endpoints else {
            return;
        };
        if start.node == target.node {
            return;
        }
        self.topology_impact.clear();
        self.topology_path.update(start, true);
        self.topology_path.update(target, false);
        self.topology_overlay_hidden = false;
        self.comparison_path_queued = true;
        self.launch_comparison_path();
        self.set_view_mode(cx, ViewMode::Graph);
    }

    fn launch_comparison_path(&mut self) {
        if !self.comparison_path_queued || !self.topology_path.can_search() {
            return;
        }
        self.comparison_path_queued = false;
        if let Some(database) = self
            .worker_config
            .as_ref()
            .and_then(|config| config.database.as_deref())
        {
            self.topology_path
                .launch(&mut self.topology_worker, database, self.signal.clone());
        }
    }

    /// Shows the loaded rows on the Overview and grows its bars.
    fn activate_overview(&mut self, cx: &mut Cx) {
        let now = crate::table::now_ms();
        let table = self.table(cx);
        if let (Some(table), Some(mut panel)) = (
            table.borrow::<ResourceTable>(),
            self.ui
                .widget(cx, ids!(overview_panel))
                .borrow_mut::<OverviewPanel>(),
        ) {
            panel.show(cx, table.loaded_rows(), now);
        }
        if let Some(mut ops) = self
            .ui
            .widget(cx, ids!(ops_panel))
            .borrow_mut::<OperationsPanel>()
        {
            ops.ensure_report_for_overview(cx);
        }
        self.sync_overview_isolated(cx);
    }

    /// Hands the loaded rows to the Overview after a page or snapshot lands.
    pub(super) fn sync_overview_rows(&self, cx: &mut Cx) {
        let now = crate::table::now_ms();
        let table = self.table(cx);
        let Some(table) = table.borrow::<ResourceTable>() else {
            return;
        };
        if let Some(mut panel) = self
            .ui
            .widget(cx, ids!(overview_panel))
            .borrow_mut::<OverviewPanel>()
        {
            panel.set_rows(cx, table.loaded_rows(), now);
        }
    }

    /// Copies the Collection status isolated count to the Overview card.
    fn sync_overview_isolated(&self, cx: &mut Cx) {
        let isolated = self
            .ui
            .widget(cx, ids!(ops_panel))
            .borrow::<OperationsPanel>()
            .and_then(|panel| panel.isolated_resources());
        if let Some(mut panel) = self
            .ui
            .widget(cx, ids!(overview_panel))
            .borrow_mut::<OverviewPanel>()
        {
            panel.set_isolated(cx, isolated);
        }
    }

    /// A drill-down row applies its account, region or kind to the current
    /// inventory filter and opens Inventory, as the inspector links do.
    fn handle_overview_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let action = self
            .ui
            .widget(cx, ids!(overview_panel))
            .borrow_mut::<OverviewPanel>()
            .and_then(|mut panel| panel.handle_actions(cx, actions));
        let Some(action) = action else {
            return;
        };
        let value = match &action {
            OverviewAction::Account(value)
            | OverviewAction::Region(value)
            | OverviewAction::Kind(value) => value,
        };
        if value.is_empty() {
            return;
        }
        let mut filter = self.filter(cx);
        match action {
            OverviewAction::Account(value) => filter.account = Some(value),
            OverviewAction::Region(value) => filter.region = Some(value),
            OverviewAction::Kind(value) => filter.kind = Some(value),
        }
        // The Overview counts every loaded row, so the table it opens must show
        // them all too: a drill-down widens the CHANGED window back to Any time.
        self.set_changed_within(cx, ChangedWithin::Any);
        self.open_inventory_filter(cx, filter);
    }

    fn handle_fleet_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let action = self
            .ui
            .widget(cx, ids!(ops_panel))
            .borrow_mut::<OperationsPanel>()
            .and_then(|mut panel| panel.handle_actions(cx, actions));
        if let Some(OperationsAction::OpenScope {
            account, region, ..
        }) = action
        {
            self.open_inventory_filter(
                cx,
                Filter {
                    account: Some(account),
                    region: Some(region),
                    ..Filter::default()
                },
            );
        }
    }

    pub(super) fn open_inventory_filter(&mut self, cx: &mut Cx, filter: Filter) {
        self.set_view_mode(cx, ViewMode::Table);
        if self.request_filter(cx, filter.clone()) {
            self.sync_filter_inputs(cx, &filter);
        }
    }

    fn handle_saved_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let action = self
            .ui
            .widget(cx, ids!(saved_panel))
            .borrow_mut::<WorkflowPanel>()
            .and_then(|mut panel| panel.take_action(cx, actions));
        match action {
            Some(WorkflowAction::ApplyFilter(filter)) => self.open_inventory_filter(cx, filter),
            Some(WorkflowAction::OpenResource(bookmark)) => {
                self.investigation_override = Some(bookmark);
                self.set_view_mode(cx, ViewMode::Investigation);
            }
            Some(WorkflowAction::ExportLoadedRows) => self.copy_inventory_rows(cx),
            None => {}
        }
    }

    fn copy_inventory_rows(&self, cx: &mut Cx) {
        const MAX_CLIPBOARD_ROWS: usize = 5_000;
        let table = self.table(cx);
        let Some(table) = table.borrow::<ResourceTable>() else {
            return;
        };
        let rows = table.loaded_rows();
        let limit = rows.len().min(MAX_CLIPBOARD_ROWS);
        let (tsv, count) = crate::workflows::export_loaded_tsv_bounded(
            rows.get(..limit).unwrap_or_default(),
            2_097_152,
        );
        let message = if count == 0 {
            "There are no loaded resources to copy".to_owned()
        } else {
            cx.copy_to_clipboard(&tsv);
            tsv_copy_status(count, rows.len())
        };
        if let Some(mut panel) = self
            .ui
            .widget(cx, ids!(saved_panel))
            .borrow_mut::<WorkflowPanel>()
        {
            panel.set_status(cx, &message);
        }
    }

    fn handle_path_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let start = self.ui.button(cx, ids!(path_start)).clicked(actions);
        let target = self.ui.button(cx, ids!(path_target)).clicked(actions);
        if (start || target)
            && let Some(row) = self.selected_row(cx)
        {
            self.comparison_path_queued = false;
            let displaying_path = self.topology_path.graph().is_some();
            self.topology_path.update(row.into(), start);
            if displaying_path && self.topology_path.graph().is_none() {
                self.request_expansion(cx);
            }
            self.sync_view(cx);
        }
        if self.ui.button(cx, ids!(path_clear)).clicked(actions) {
            self.comparison_path_queued = false;
            let displaying_path = self.topology_path.graph().is_some();
            self.topology_path.clear();
            if displaying_path {
                self.request_expansion(cx);
            }
            self.sync_view(cx);
        }
        if self.ui.button(cx, ids!(path_run)).clicked(actions)
            && let Some(database) = self
                .worker_config
                .as_ref()
                .and_then(|config| config.database.as_deref())
        {
            self.comparison_path_queued = false;
            self.topology_overlay_hidden = false;
            let displaying_path = self.topology_graph().is_some();
            self.topology_impact.clear();
            self.topology_path
                .launch(&mut self.topology_worker, database, self.signal.clone());
            if displaying_path && self.topology_graph().is_none() {
                self.request_expansion(cx);
            }
            self.sync_view(cx);
        }
        if self.ui.button(cx, ids!(path_copy)).clicked(actions) {
            cx.copy_to_clipboard(self.topology_path.evidence());
        }
    }

    fn handle_impact_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(impact_copy)).clicked(actions) {
            cx.copy_to_clipboard(self.topology_impact.evidence());
        }
        let had_graph = self.topology_graph().is_some();
        if self.ui.button(cx, ids!(impact_clear)).clicked(actions) {
            self.topology_impact.clear();
        } else if self.ui.button(cx, ids!(impact_run)).clicked(actions)
            && let Some(row) = self.selected_row(cx)
            && let Some(database) = self
                .worker_config
                .as_ref()
                .and_then(|config| config.database.as_deref())
        {
            self.comparison_path_queued = false;
            self.topology_overlay_hidden = false;
            self.topology_path.invalidate_result();
            self.topology_impact.launch(
                &mut self.topology_worker,
                database,
                row.into(),
                self.signal.clone(),
            );
        } else {
            return;
        }
        if had_graph && self.topology_graph().is_none() {
            self.request_expansion(cx);
        }
        self.sync_view(cx);
    }

    pub(super) fn sync_topology_impact(&self, cx: &mut Cx) {
        let can_run = self.topology_impact.available()
            && self.selected_row(cx).is_some()
            && self
                .worker_config
                .as_ref()
                .is_some_and(|config| config.database.is_some());
        self.ui
            .button(cx, ids!(impact_run))
            .set_enabled(cx, can_run);
        self.ui
            .button(cx, ids!(impact_copy))
            .set_enabled(cx, !self.topology_impact.evidence().is_empty());
        self.ui
            .button(cx, ids!(impact_clear))
            .set_enabled(cx, self.topology_impact.active());
        // The status row only takes canvas height once an impact root is set.
        self.ui
            .widget(cx, ids!(impact_controls))
            .set_visible(cx, self.topology_impact.active());
        self.ui
            .label(cx, ids!(impact_status))
            .set_text(cx, &self.topology_impact.status());
    }

    pub(super) fn sync_topology_path(&self, cx: &mut Cx) {
        let has_selection = self.selected_row(cx).is_some();
        self.ui
            .button(cx, ids!(path_start))
            .set_enabled(cx, has_selection);
        self.ui
            .button(cx, ids!(path_target))
            .set_enabled(cx, has_selection);
        self.ui.button(cx, ids!(path_run)).set_enabled(
            cx,
            self.topology_path.can_search()
                && self
                    .worker_config
                    .as_ref()
                    .is_some_and(|config| config.database.is_some()),
        );
        self.ui.button(cx, ids!(path_clear)).set_enabled(
            cx,
            self.topology_path.start.is_some() || self.topology_path.target.is_some(),
        );
        self.ui
            .button(cx, ids!(path_copy))
            .set_enabled(cx, !self.topology_path.evidence().is_empty());
        for (widget, label, endpoint) in [
            (ids!(path_from_label), "Start", &self.topology_path.start),
            (ids!(path_to_label), "Target", &self.topology_path.target),
        ] {
            let value = endpoint.as_ref().map_or_else(
                || format!("{label} · not set"),
                |node| format!("{label} · {}   {}", node.title, node.node.id),
            );
            self.ui.label(cx, widget).set_text(cx, &value);
        }
        let path = &self.topology_path;
        self.ui.widget(cx, ids!(path_controls)).set_visible(
            cx,
            path.start.is_some() || path.target.is_some() || !path.evidence().is_empty(),
        );
        self.ui
            .label(cx, ids!(path_status))
            .set_text(cx, self.topology_path.status());
        let chain = self.ui.label(cx, ids!(path_chain));
        chain.set_visible(cx, !self.topology_path.chain().is_empty());
        chain.set_text(cx, self.topology_path.chain());
    }
}

/// The status line after a TSV copy of `count` of the `loaded` resources. Only a
/// single resource takes the singular noun.
fn tsv_copy_status(count: usize, loaded: usize) -> String {
    if count == loaded {
        let noun = if count == 1 { "resource" } else { "resources" };
        format!("Copied {count} loaded {noun} as TSV")
    } else {
        format!("Copied the first {count} of {loaded} loaded resources as TSV")
    }
}

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;
