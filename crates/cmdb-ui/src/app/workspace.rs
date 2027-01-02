use super::{
    App, ChangedWithin, Filter, ResourceTable, TipRequest, ViewMode, dim_tab, highlight_tab,
};
use crate::dag::estate::scope::{
    CHIP_SLOTS, clamp_page, page_count, page_label, page_services, service_chips, swatch, toggle,
};
use crate::dag::estate::{
    EstateDisplayOptions, EstateMap, EstateMapAction, EstateState, EstateTipAction,
};
use crate::data::Row;
use crate::investigate::InvestigationPanel;
use crate::operations::{OperationsAction, OperationsPanel};
use crate::overview::{OverviewAction, OverviewPanel};
use crate::topology_path::Endpoint;
use crate::workflows::{WorkflowAction, WorkflowPanel};
use inventory_read::model::GraphNode;
use makepad_widgets::{
    Actions, ButtonWidgetRefExt, Cx, LabelWidgetRefExt, LiveId, PortalListWidgetRefExt,
    ScriptApply, ScriptMod, Splitter, SplitterAlign, SplitterCollapse, SplitterWidgetRefExt,
    TextInputWidgetRefExt, TooltipPosition, ViewRef, ViewWidgetRefExt, WidgetActionsApi, WidgetRef,
    WidgetUid, ids, script_apply_eval, vec4,
};

pub(super) const COMPACT_INSPECTOR_BREAKPOINT: f64 = 1_100.0;

pub(super) const RAIL_MIN_WIDTH: f64 = 200.0;
pub(super) const INSPECTOR_MIN_WIDTH: f64 = 220.0;

pub(super) const PANE_MAX_SHARE: f64 = 0.4;

pub(super) fn clamp_pane_width(width: f64, window: f64, minimum: f64) -> f64 {
    let ceiling = (window * PANE_MAX_SHARE).max(minimum);
    width.max(minimum).min(ceiling)
}

const TOP_CONTROLS: [(TopControl, ViewMode, &[LiveId]); 8] = [
    (TopControl::Inventory, ViewMode::Table, ids!(table_tab)),
    (TopControl::Estate, ViewMode::Estate, ids!(estate_tab)),
    (TopControl::Overview, ViewMode::Overview, ids!(overview_tab)),
    (TopControl::Tags, ViewMode::Tags, ids!(tags_tab)),
    (TopControl::Cost, ViewMode::Cost, ids!(cost_tab)),
    (TopControl::Ontology, ViewMode::Ontology, ids!(ontology_tab)),
    (TopControl::Questions, ViewMode::Questions, ids!(questions_tab)),
    (
        TopControl::CollectionStatus,
        ViewMode::Fleet,
        ids!(collection_status),
    ),
];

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

const INSPECTOR_TIPS: [(&[LiveId], &[LiveId]); 3] = [
    (ids!(detail_name_block), ids!(detail_name)),
    (ids!(detail_id_block), ids!(detail_id)),
    (ids!(detail_hash_block), ids!(detail_hash)),
];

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

const OVERVIEW_TAG_TIPS: [(&[LiveId], &[LiveId]); 8] = [
    (ids!(overview_tag_0_row), ids!(overview_tag_0_name)),
    (ids!(overview_tag_1_row), ids!(overview_tag_1_name)),
    (ids!(overview_tag_2_row), ids!(overview_tag_2_name)),
    (ids!(overview_tag_3_row), ids!(overview_tag_3_name)),
    (ids!(overview_tag_4_row), ids!(overview_tag_4_name)),
    (ids!(overview_tag_5_row), ids!(overview_tag_5_name)),
    (ids!(overview_tag_6_row), ids!(overview_tag_6_name)),
    (ids!(overview_tag_7_row), ids!(overview_tag_7_name)),
];

const ESTATE_CHIPS: [(&[LiveId], &[LiveId], &[LiveId]); CHIP_SLOTS] = [
    (
        ids!(estate_service_0),
        ids!(estate_swatch_0),
        ids!(estate_service_row_0),
    ),
    (
        ids!(estate_service_1),
        ids!(estate_swatch_1),
        ids!(estate_service_row_1),
    ),
    (
        ids!(estate_service_2),
        ids!(estate_swatch_2),
        ids!(estate_service_row_2),
    ),
    (
        ids!(estate_service_3),
        ids!(estate_swatch_3),
        ids!(estate_service_row_3),
    ),
    (
        ids!(estate_service_4),
        ids!(estate_swatch_4),
        ids!(estate_service_row_4),
    ),
    (
        ids!(estate_service_5),
        ids!(estate_swatch_5),
        ids!(estate_service_row_5),
    ),
    (
        ids!(estate_service_6),
        ids!(estate_swatch_6),
        ids!(estate_service_row_6),
    ),
    (
        ids!(estate_service_7),
        ids!(estate_swatch_7),
        ids!(estate_service_row_7),
    ),
];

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TopControl {
    Inventory,
    Estate,
    Overview,
    Tags,
    Cost,
    Ontology,
    Questions,
    CollectionStatus,
}

pub(super) fn active_top_control(mode: ViewMode) -> TopControl {
    match mode {
        ViewMode::Table | ViewMode::Graph | ViewMode::Investigation | ViewMode::Saved => {
            TopControl::Inventory
        }
        ViewMode::Estate => TopControl::Estate,
        ViewMode::Overview => TopControl::Overview,
        ViewMode::Tags => TopControl::Tags,
        ViewMode::Cost => TopControl::Cost,
        ViewMode::Ontology => TopControl::Ontology,
        ViewMode::Questions => TopControl::Questions,
        ViewMode::Fleet => TopControl::CollectionStatus,
    }
}

pub(super) fn is_active(control: TopControl, mode: ViewMode) -> bool {
    active_top_control(mode) == control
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
        self.ui
            .widget(cx, ids!(workspace_brand))
            .set_visible(cx, !self.compact_layout);
        let commands = self.ui.button(cx, ids!(command_search));
        commands.set_visible(cx, !self.compact_layout);
        commands.set_text(
            cx,
            if cfg!(target_os = "macos") {
                "Go to · Cmd+P"
            } else {
                "Go to · Ctrl+P"
            },
        );
        let mut tag_search = self.ui.text_input(cx, ids!(estate_tag_search));
        let width = if self.compact_layout {
            150.0_f64
        } else {
            210.0
        };
        script_apply_eval!(cx, tag_search, {width: #(width)});
        self.sync_workspace_visibility(cx);
        self.ui
            .widget(cx, ids!(saved_views))
            .set_visible(cx, self.view_mode == ViewMode::Table);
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
        self.sql_action.sync_toggle(cx, &self.ui);
        self.ui.button(cx, ids!(map_focus)).set_text(
            cx,
            if focused {
                "Exit map focus"
            } else {
                "Map focus"
            },
        );
        self.sync_workspace_rails(cx, focused);
    }
    fn sync_workspace_visibility(&mut self, cx: &mut Cx) {
        for (pane, visible) in [
            (
                ids!(inventory_workspace),
                matches!(
                    self.view_mode,
                    ViewMode::Table | ViewMode::Graph | ViewMode::Estate
                ),
            ),
            (ids!(ops_workspace), self.view_mode == ViewMode::Fleet),
            (ids!(tags_workspace), self.view_mode == ViewMode::Tags),
            (ids!(cost_workspace), self.view_mode == ViewMode::Cost),
            (
                ids!(questions_workspace),
                self.view_mode == ViewMode::Questions,
            ),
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
    }
    fn sync_workspace_rails(&mut self, cx: &mut Cx, focused: bool) {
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

    fn handle_hover_tips(&mut self, cx: &mut Cx, actions: &Actions) {
        for (row_id, chip_id) in RAIL_TIPS {
            let row = self.ui.view(cx, row_id);
            let Some(request) = hover_action(&row, actions).map(|hovered| {
                if hovered {
                    let chip = self.ui.button(cx, chip_id);
                    let cut = crate::tips::chip_is_cut_short(cx, &chip);
                    tip_for(cx, &row, &chip.text(), cut, TooltipPosition::Right)
                } else {
                    TipRequest::Hide
                }
            }) else {
                continue;
            };
            self.apply_tip(cx, request);
        }
        self.hover_label_tips(cx, actions, &INSPECTOR_TIPS, TooltipPosition::Left);
        self.hover_label_tips(cx, actions, &OVERVIEW_KIND_TIPS, TooltipPosition::Right);
        self.hover_label_tips(cx, actions, &OVERVIEW_TAG_TIPS, TooltipPosition::Left);
    }

    fn hover_label_tips(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        pairs: &[(&[LiveId], &[LiveId])],
        side: TooltipPosition,
    ) {
        for &(row_id, label_id) in pairs {
            let row = self.ui.view(cx, row_id);
            let Some(request) = hover_action(&row, actions).map(|hovered| {
                if hovered {
                    let label = self.ui.label(cx, label_id);
                    let cut = crate::tips::label_is_cut_short(cx, &label);
                    tip_for(cx, &row, &label.text(), cut, side)
                } else {
                    TipRequest::Hide
                }
            }) else {
                continue;
            };
            self.apply_tip(cx, request);
        }
    }

    fn handle_operations_tips(&mut self, cx: &mut Cx, actions: &Actions) {
        let list = self.ui.portal_list(cx, ids!(queue));
        let requests = list
            .items_with_actions(actions)
            .into_iter()
            .filter_map(|(_, item)| {
                let card = item.view(cx, ids!(scope_card));
                hover_action(&card, actions).map(|hovered| {
                    if hovered {
                        match operations_row_tip(cx, &item) {
                            Some(text) => TipRequest::Show {
                                rect: card.area().rect(cx),
                                text,
                                side: TooltipPosition::Bottom,
                            },
                            None => TipRequest::Hide,
                        }
                    } else {
                        TipRequest::Hide
                    }
                })
            })
            .collect::<Vec<_>>();
        for request in requests {
            self.apply_tip(cx, request);
        }
    }

    pub(super) fn toggle_map_focus(&mut self, cx: &mut Cx) {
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

    pub(super) fn handle_workspace_navigation(&mut self, cx: &mut Cx, actions: &Actions) {
        self.handle_hover_tips(cx, actions);
        self.handle_operations_tips(cx, actions);
        self.hold_pane_widths(cx);
        if self.ui.button(cx, ids!(command_search)).clicked(actions) {
            self.toggle_command_palette(cx);
            return;
        }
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
            self.toggle_map_focus(cx);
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

    pub(super) fn activate_workspace(&mut self, cx: &mut Cx) {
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
                    panel.set_resource(cx, node);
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
            ViewMode::Estate => {}
            ViewMode::Overview => self.activate_overview(cx),
            ViewMode::Tags => self.sync_inventory_panels(cx),
            ViewMode::Cost => self.activate_cost(cx),
            ViewMode::Ontology => self.activate_ontology(cx),
            ViewMode::Questions => self.activate_questions(cx),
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
        let path_completed = self.topology_path.poll();
        let impact_completed = self.topology_impact.poll();
        if path_completed {
            self.launch_comparison_path();
        }
        if (path_completed || impact_completed) && self.view_mode == ViewMode::Graph {
            self.sync_view(cx);
        }
        self.poll_investigation(cx);
    }

    fn poll_investigation(&mut self, cx: &mut Cx) {
        if self.view_mode != ViewMode::Investigation {
            return;
        }
        let widget = self.ui.widget(cx, ids!(investigation_panel));
        let Some(mut panel) = widget.borrow_mut::<InvestigationPanel>() else {
            return;
        };
        panel.poll(cx);
        let delta = investigation_delta(self.investigation_override.as_ref(), &panel);
        panel.set_baseline_delta(cx, &delta);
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
            ViewMode::Tags => self.handle_tags_actions(cx, actions),
            ViewMode::Cost => self.handle_cost_actions(cx, actions),
            ViewMode::Table => self.handle_table_export(cx, actions),
            ViewMode::Ontology => self.handle_ontology_actions(cx, actions),
            ViewMode::Questions => self.handle_question_actions(cx, actions),
        }
    }

    fn handle_table_export(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(export_csv)).clicked(actions) {
            self.export_table_csv(cx);
        }
    }

    pub(super) fn export_table_csv(&mut self, cx: &mut Cx) {
        const MAX_CSV_ROWS: usize = 5_000;
        const MAX_CSV_BYTES: usize = 2_097_152;
        let table = self.table(cx);
        let Some(mut present_table) = table.borrow_mut::<ResourceTable>() else {
            return;
        };
        let total = present_table.visible_len();
        let message = if let Some(reason) = present_table.export_blocked() {
            reason
        } else {
            let (csv, count) = crate::table::rows_to_csv(
                present_table.display_rows(),
                MAX_CSV_ROWS,
                MAX_CSV_BYTES,
            );
            if count > 0 {
                cx.copy_to_clipboard(&csv);
            }
            crate::table::copy_status(count, total)
        };
        present_table.set_status_note(Some(message));
        drop(present_table);
        self.refresh(cx);
    }

    pub(super) fn sync_panes(&mut self, cx: &mut Cx) {
        let mode = self.view_mode;
        let estate = mode == ViewMode::Estate;
        self.ui.label(cx, ids!(inventory_workspace_title)).set_text(
            cx,
            match mode {
                ViewMode::Graph => "Relationships",
                ViewMode::Estate => "Resource map",
                ViewMode::Table
                | ViewMode::Fleet
                | ViewMode::Investigation
                | ViewMode::Saved
                | ViewMode::Overview
                | ViewMode::Tags
                | ViewMode::Cost
                | ViewMode::Questions
                | ViewMode::Ontology => "Inventory",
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
        let leaving_estate = self.ui.view(cx, ids!(estate_pane)).visible() && !estate;
        self.ui.view(cx, ids!(estate_pane)).set_visible(cx, estate);
        if leaving_estate {
            self.apply_tip(cx, TipRequest::Hide);
            let selected = self
                .table(cx)
                .borrow::<ResourceTable>()
                .and_then(|table| table.selected_row());
            crate::chrome::write_details(&self.ui, cx, selected, self.expanded_tags.as_deref());
        }
        for (id, visible) in [
            (ids!(table_status), mode == ViewMode::Table),
            (ids!(search_box), !estate),
            (ids!(search_input), !estate),
            (ids!(open_resource_graph), mode == ViewMode::Table),
            (ids!(estate_status), estate),
            (ids!(estate_tags), estate && crate::data::deployed_only()),
            (ids!(estate_tag_search), estate && self.tag_mode),
            (ids!(estate_view_connections), estate),
            (ids!(estate_view_containment), estate),
            (ids!(estate_view_event_flow), estate),
            (ids!(estate_open), estate),
            (ids!(estate_fit), estate),
            (ids!(estate_limit), false),
        ] {
            self.ui.widget(cx, id).set_visible(cx, visible);
        }
        let refresh = self.ui.button(cx, ids!(refresh_button));
        refresh.set_text(
            cx,
            if mode == ViewMode::Table && crate::data::deployed_only() {
                "Refresh all"
            } else {
                "Refresh"
            },
        );
        if estate {
            self.sync_estate_view_tabs(cx);
            self.sync_estate_map(cx);
        } else {
            refresh.set_visible(cx, true);
        }
    }

    fn sync_estate_view_tabs(&mut self, cx: &mut Cx) {
        for (id, view) in [
            (ids!(estate_view_connections), crate::dag::estate::views::EstateView::Estate),
            (ids!(estate_view_containment), crate::dag::estate::views::EstateView::Containment),
            (ids!(estate_view_event_flow), crate::dag::estate::views::EstateView::EventFlow),
        ] {
            let tab = self.ui.button(cx, id);
            if self.estate_view == view {
                highlight_tab(cx, tab);
            } else {
                dim_tab(cx, tab);
            }
        }
    }

    pub(super) fn show_finished_map(&mut self, cx: &mut Cx) {
        let finished = self
            .ui
            .widget(cx, ids!(estate_canvas))
            .borrow_mut::<EstateMap>()
            .is_some_and(|mut map| map.layout_finished() || map.view_finished());
        if finished {
            self.sync_estate_map(cx);
        }
    }

    pub(super) fn sync_estate_map(&mut self, cx: &mut Cx) {
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        let table = self.table(cx);
        let (Some(mut map), Some(present_table)) = (
            canvas.borrow_mut::<EstateMap>(),
            table.borrow::<ResourceTable>(),
        ) else {
            return;
        };
        let connections_error = present_table.estate_error();
        let inventory_error = present_table.inventory_error();
        let error = inventory_error.or(connections_error);
        let state = match error {
            Some(present_error)
                if present_table.estate().nodes.is_empty()
                    && (present_table.estate().unclassified > 0
                        || present_table.estate().unreadable > 0) =>
            {
                EstateState::FailedWithUnverified {
                    error: present_error,
                    unknown: present_table.estate().unclassified,
                    unreadable: present_table.estate().unreadable,
                }
            }
            Some(present_error) if present_table.estate().nodes.is_empty() => {
                EstateState::Failed(present_error)
            }
            Some(_) => EstateState::Ready,
            None if present_table.estate_loaded()
                && (present_table.estate().unclassified > 0
                    || present_table.estate().unreadable > 0) =>
            {
                EstateState::ReadyWithUnverified {
                    unknown: present_table.estate().unclassified,
                    unreadable: present_table.estate().unreadable,
                }
            }
            None if present_table.estate_loaded() => EstateState::Ready,
            None => EstateState::Loading,
        };
        let ready = matches!(
            state,
            EstateState::Ready | EstateState::ReadyWithUnverified { .. }
        );
        let all = present_table.filter().class == crate::data::RecordClass::All;
        let can_sample =
            all && present_table.estate().nodes.len() > crate::dag::estate::layout::SAMPLE_NODES;
        let sample = can_sample && self.estate_sample;
        let toggle = self.ui.button(cx, ids!(estate_limit));
        toggle.set_visible(cx, can_sample && self.view_mode == ViewMode::Estate);
        toggle.set_text(cx, if sample { "Show all" } else { "12k view" });
        let no_bench = present_table.filter().class == crate::data::RecordClass::WithoutBenchmarks;
        let (untagged, unknown, grouping_key) = if self.tag_mode {
            let (untagged, unknown, grouping_key) = self.tag_projection.counts_for(present_table.estate(), &self.tag_key);
            (untagged, unknown, grouping_key)
        } else {
            (0, 0, None)
        };
        let shown_key = if self.tag_mode && self.tag_key.contains('=') {
            self.tag_key.split_once('=').map_or_else(|| self.tag_key.clone(), |(key, _)| key.to_owned())
        } else if self.tag_mode && !self.tag_key.is_empty() {
            self.tag_key.clone()
        } else if self.tag_mode && grouping_key.is_some() {
            grouping_key.clone().unwrap_or_default()
        } else {
            String::new()
        };
        let (shown_untagged, shown_unknown) = if self.tag_mode && !shown_key.is_empty() {
            self.tag_projection.counts_for_shown(present_table.estate(), &shown_key)
        } else {
            (0, 0)
        };
        let (shown, fingerprint) = if self.tag_mode && self.tag_key.contains('=') {
            let (key, value) = self.tag_key.split_once('=').unwrap_or_default();
            self.tag_projection.get_group(present_table.estate(), key, value)
        } else if self.tag_mode && !self.tag_key.is_empty() {
            self.tag_projection
                .get_key_scoped(present_table.estate(), &self.tag_key)
        } else if self.tag_mode && grouping_key.is_some() {
            self.tag_projection.get_key_scoped(present_table.estate(), grouping_key.as_deref().unwrap_or_default())
        } else if self.tag_mode {
            self.tag_projection
                .get(present_table.estate(), &self.tag_query)
        } else {
            (present_table.estate(), present_table.estate_fingerprint())
        };
        self.ui
            .widget(cx, ids!(estate_tag_key))
            .set_visible(cx, self.tag_mode && self.view_mode == ViewMode::Estate);
        let (untagged, unknown) = (shown_untagged, shown_unknown);
        let untagged_label = self.ui.label(cx, ids!(estate_tag_untagged));
        untagged_label.set_visible(cx, self.tag_mode && !shown_key.is_empty() && self.view_mode == ViewMode::Estate);
        untagged_label.set_text(cx, &crate::app::tag_map::tag_scope_label(&shown_key, crate::app::tag_map::resource_shown_count(shown), untagged, unknown));
        self.ui.button(cx, ids!(estate_tags)).set_text(
            cx,
            if self.tag_mode {
                "Dependencies"
            } else {
                "Shared tags"
            },
        );
        self.ui
            .widget(cx, ids!(estate_tag_search))
            .set_visible(cx, self.tag_mode && self.view_mode == ViewMode::Estate);
        let display_state = if ready
            && self.tag_mode
            && shown.nodes.is_empty()
            && !present_table.estate().nodes.is_empty()
        {
            EstateState::EmptyTags(&self.tag_query)
        } else {
            state
        };
        if self.estate_view == crate::dag::estate::views::EstateView::Estate {
            map.set_display(
                cx,
                shown,
                display_state,
                EstateDisplayOptions::new(self.tag_mode || all || no_bench, sample, fingerprint),
            );
        } else {
            map.set_view(cx, shown, display_state, self.estate_view);
        }
        map.reveal_scope();
        let selected = present_table.selected_key();
        map.select_key(cx, selected.as_deref());
        let mut status = if matches!(state, EstateState::FailedWithUnverified { .. })
            || (matches!(state, EstateState::Failed(_)) && present_table.estate().excluded > 0)
        {
            map.message().to_owned()
        } else if ready {
            let mut status = estate_status(
                map.model(),
                present_table.estate(),
                present_table.estate().edges_truncated || connections_error.is_some(),
            );
            if all {
                status = format!(
                    "{} of {} nodes · {} connections{}",
                    map.model().layout().node_count(),
                    present_table.estate().nodes.len(),
                    map.model().layout().edges().len(),
                    if sample { " · sample" } else { "" }
                );
                if present_table.estate().edges_truncated || connections_error.is_some() {
                    status.push_str(" · connections incomplete");
                }
                if let Some(missing) = missing_connections(map.model()) {
                    status.push_str(" · ");
                    status.push_str(&missing);
                }
            }
            let unresolved = present_table.estate().unresolved_references;
            if unresolved > 0 {
                status.push_str(" · ");
                status.push_str(&cmdb_ui::naming::counted(
                    unresolved,
                    "reference to a resource not in the inventory",
                    "references to resources not in the inventory",
                ));
            }
            if no_bench {
                status.push_str(" · awsi-bench- hidden");
            }
            append_unverified_records(&mut status, present_table.estate());
            status
        } else if inventory_error.is_some() {
            String::from("Couldn't load estate")
        } else if connections_error.is_some() {
            String::from("Deployment unavailable")
        } else {
            String::new()
        };
        if ready && self.tag_mode {
            let tags = shown
                .nodes
                .iter()
                .filter(|r| r.key.starts_with(inventory_relationships::tags::HUB_PREFIX))
                .count();
            status = format!(
                "{} · {} · {}",
                cmdb_ui::naming::items(
                    shown.nodes.len().saturating_sub(tags),
                    "resource",
                    "resources"
                ),
                cmdb_ui::naming::items(tags, "tag", "tags"),
                cmdb_ui::naming::items(shown.edges.len(), "membership", "memberships")
            );
            if shown.edges_truncated {
                status.push_str(" · incomplete");
            }
            append_unverified_records(&mut status, present_table.estate());
        }
        if map.layout_waiting() {
            "Laying out the map…".clone_into(&mut status);
        }
        if ready && inventory_error.is_some() {
            status.push_str(" · refresh failed; showing last loaded map");
        }
        let can_retry = inventory_error.is_some();
        let has_selection = map.selected_key().is_some();
        let next_selected = has_selection
            .then(|| present_table.selected_row())
            .flatten();
        drop(map);
        drop(present_table);
        if self.view_mode == ViewMode::Estate {
            crate::chrome::write_details(
                &self.ui,
                cx,
                next_selected,
                self.expanded_tags.as_deref(),
            );
        }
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
        for (index, (chip_id, swatch_id, row_id)) in ESTATE_CHIPS.iter().enumerate() {
            let chip = chips.get(index);
            self.ui.view(cx, row_id).set_visible(cx, chip.is_some());
            let mut dot = self.ui.view(cx, swatch_id);
            dot.set_visible(cx, chip.is_some());
            if let Some(present_chip) = chip {
                let [r, g, b] = swatch(present_chip.color);
                let fill = vec4(r, g, b, 1.0);
                script_apply_eval!(cx, dot, {draw_bg +: {color: #(fill)}});
            }
            let button = self.ui.button(cx, chip_id);
            button.set_visible(cx, chip.is_some());
            if let Some(present_chip) = chip {
                button.set_text(cx, &present_chip.text);
                let active = scope.as_deref() == shown.get(index).map(|s| s.name.as_str());
                crate::chrome::style_scope_chip(cx, button, active);
            }
        }
        self.sync_estate_pager(cx, services.len(), page);
    }

    fn sync_estate_pager(&mut self, cx: &mut Cx, total: usize, page: usize) {
        let pages = page_count(total);
        let inner_page = clamp_page(total, page);
        let paged = pages > 1;
        let label = self.ui.label(cx, ids!(estate_service_page));
        label.set_visible(cx, paged);
        label.set_text(
            cx,
            &if paged {
                page_label(total, inner_page)
            } else {
                String::new()
            },
        );
        let prev = self.ui.button(cx, ids!(estate_service_prev));
        prev.set_visible(cx, paged);
        prev.set_enabled(cx, inner_page > 0);
        let next = self.ui.button(cx, ids!(estate_service_next));
        next.set_visible(cx, paged);
        next.set_enabled(cx, inner_page.saturating_add(1) < pages);
    }

    fn handle_estate_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        if self.handle_tag_controls(cx, actions, true) {
            self.sync_estate_map(cx);
            return;
        }
        if self.ui.button(cx, ids!(estate_view_connections)).clicked(actions) {
            self.estate_view = crate::dag::estate::views::EstateView::Estate;
            self.sync_estate_map(cx);
        }
        if self.ui.button(cx, ids!(estate_view_containment)).clicked(actions) {
            self.estate_view = crate::dag::estate::views::EstateView::Containment;
            self.sync_estate_map(cx);
        }
        if self.ui.button(cx, ids!(estate_view_event_flow)).clicked(actions) {
            self.estate_view = crate::dag::estate::views::EstateView::EventFlow;
            self.sync_estate_map(cx);
        }
        if self.ui.button(cx, ids!(estate_limit)).clicked(actions) {
            self.estate_sample = !self.estate_sample;
            self.sync_estate_map(cx);
        }
        if self.ui.button(cx, ids!(estate_fit)).clicked(actions)
            && let Some(mut map) = canvas.borrow_mut::<EstateMap>()
        {
            map.fit(cx);
        }
        self.handle_estate_scope(cx, actions);
        self.handle_estate_tips(cx, actions, canvas.widget_uid());
        self.handle_estate_service_tips(cx, actions);
        if self.ui.button(cx, ids!(estate_open)).clicked(actions) {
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
        let Some(present_key) = key else {
            let changed = !open
                && self
                    .table(cx)
                    .borrow_mut::<ResourceTable>()
                    .is_some_and(|mut table| table.clear_selection(cx));
            if changed {
                self.clear_estate_graph(cx);
            }
            if !open {
                self.sync_estate_map(cx);
            }
            return;
        };
        if self.tag_mode && let Some(group) = crate::app::tag_map::tag_group_from_hub(&present_key) {
            self.remember_location(cx);
            self.tag_key = group;
            self.ui.text_input(cx, ids!(estate_tag_key)).set_text(cx, &self.tag_key);
            self.sync_estate_map(cx);
            return;
        }
        if let Some(tag) = super::drill::hub_filter(&present_key) {
            self.open_tag(cx, tag);
            return;
        }
        let row = self.estate_row(cx, &present_key);
        let Some(present_row) = row else {
            return;
        };
        if open {
            self.request_selection(cx, present_row);
            self.open_relationships(cx);
        } else {
            self.request_selection(cx, present_row);
        }
    }

    fn clear_estate_graph(&mut self, cx: &mut Cx) {
        let result = self
            .worker
            .as_ref()
            .map_or(Ok(()), crate::worker::DataWorker::invalidate_graph);
        if let Err(error) = result {
            self.apply_graph_event(cx, crate::data::Graph::default(), Some(error.to_string()));
        }
        self.refresh(cx);
    }
    fn change_estate_page(&mut self, cx: &mut Cx, forward: bool) {
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        if let Some(mut map) = canvas.borrow_mut::<EstateMap>() {
            let page = map.chip_page();
            let inner_page = if forward {
                page.saturating_add(1)
            } else {
                page.saturating_sub(1)
            };
            map.set_chip_page(inner_page);
        }
    }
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
            self.change_estate_page(cx, forward);
            self.sync_estate_scope(cx);
            return;
        }
        let mut clicked = None;
        for (index, (chip_id, _, _)) in ESTATE_CHIPS.iter().enumerate() {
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
        self.remember_location(cx);
        if let Some(mut map) = canvas.borrow_mut::<EstateMap>() {
            map.set_scope(cx, next.as_deref());
        }
        self.sync_estate_scope(cx);
    }

    fn handle_estate_service_tips(&mut self, cx: &mut Cx, actions: &Actions) {
        for (index, (chip_id, _, _)) in ESTATE_CHIPS.iter().enumerate() {
            let chip = self.ui.button(cx, chip_id);
            let view = self.ui.view(cx, chip_id);
            let request = if view.finger_hover_in(actions).is_some() {
                self.estate_service_explanation(cx, index)
                    .map(|text| TipRequest::Show {
                        rect: chip.area().rect(cx),
                        text,
                        side: TooltipPosition::Right,
                    })
            } else if view.finger_hover_out(actions).is_some() {
                Some(TipRequest::Hide)
            } else {
                continue;
            };
            if let Some(tip) = request {
                self.apply_tip(cx, tip);
            }
        }
    }

    fn estate_service_explanation(&self, cx: &mut Cx, index: usize) -> Option<String> {
        let canvas = self.ui.widget(cx, ids!(estate_canvas));
        let map = canvas.borrow::<EstateMap>()?;
        let service = page_services(map.services(), map.chip_page()).get(index)?;
        if self.filter(cx).class == crate::data::RecordClass::All {
            return Some(format!(
                "{} · {} records on the map",
                service.name, service.count
            ));
        }
        if crate::data::deployed_only() {
            return Some(format!("{} · {} deployed", service.name, service.count));
        }
        let mut text = format!(
            "{} · {} deployed · {} · {} unknown · {} unreadable",
            service.name,
            service.count,
            crate::data::additional_records(u64::try_from(service.excluded).unwrap_or(u64::MAX)),
            service.unknown,
            service.unreadable,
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

    fn open_estate_relationships(&mut self, cx: &mut Cx, key: Option<String>) {
        let Some(row) = key.and_then(|present_key| self.estate_row(cx, &present_key)) else {
            return;
        };
        self.request_selection(cx, row);
        self.open_relationships(cx);
    }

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

fn hover_action(row: &ViewRef, actions: &Actions) -> Option<bool> {
    if row.finger_hover_in(actions).is_some() {
        return Some(true);
    }
    row.finger_hover_out(actions).is_some().then_some(false)
}

fn investigation_delta(
    bookmark: Option<&crate::workflows::Bookmark>,
    panel: &InvestigationPanel,
) -> String {
    let Some(bookmark) = bookmark else {
        return String::new();
    };
    let Some(current) = panel.current_record() else {
        return "Bookmark baseline · waiting for the current record".to_owned();
    };
    if bookmark.identity()
        != (
            current.account.as_str(),
            current.region.as_str(),
            current.kind.as_str(),
            current.id.as_str(),
        )
    {
        return String::new();
    }
    let hash = match bookmark.content_hash.as_deref() {
        Some(hash) if hash == current.content_hash => "configuration hash matches",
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

fn investigation_endpoint(record: &crate::investigate::InvestigationRecord) -> Endpoint {
    Endpoint {
        title: record.name.as_deref().unwrap_or(&record.id).to_owned(),
        node: GraphNode {
            account: record.account.clone(),
            region: record.region.clone(),
            kind: record.kind.clone(),
            id: record.id.clone(),
        },
    }
}

fn append_unverified_records(status: &mut String, estate: &crate::data::Estate) {
    crate::data::append_additional_records(status, estate.excluded);
    if estate.unclassified > 0 || estate.unreadable > 0 {
        status.push_str(&format!(
            " · {} unknown · {} unreadable",
            estate.unclassified, estate.unreadable,
        ));
    }
}

fn estate_status(
    model: &crate::dag::estate::model::EstateModel,
    estate: &crate::data::Estate,
    truncated: bool,
) -> String {
    let layout = model.layout();
    use cmdb_ui::naming::items as plural;
    let mut parts = if layout.node_count() == 0 {
        vec!["No deployed resources verified in this snapshot".to_owned()]
    } else {
        vec![plural(layout.node_count(), "resource", "resources")]
    };
    parts.extend([
        plural(estate.edges.len(), "connection", "connections"),
        plural(layout.connected_groups(), "group", "groups"),
    ]);
    if truncated {
        parts.push("connections incomplete".to_owned());
    }
    if layout.dropped_nodes() > 0 {
        parts.push(format!("{} not drawn", layout.dropped_nodes()));
    }
    parts.extend(missing_connections(model));
    parts.join(" · ")
}

fn missing_connections(model: &crate::dag::estate::model::EstateModel) -> Option<String> {
    let missing = model.missing_connections();
    (missing > 0).then(|| {
        format!(
            "{} to resources not on this map",
            cmdb_ui::naming::items(missing, "connection", "connections")
        )
    })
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
                Some((
                    investigation_endpoint(panel.pinned_record()?),
                    investigation_endpoint(panel.current_record()?),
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
        let queued = std::mem::replace(&mut self.comparison_path_queued, false);
        if let Some(database) = self
            .worker_config
            .as_ref()
            .and_then(|config| config.database.as_deref())
        {
            self.topology_path
                .launch(&mut self.topology_worker, database, self.signal.clone());
        } else if queued && self.topology_path.can_search() {
            self.topology_path.portable_note =
                Some(crate::topology_path::PORTABLE_PATH_MESSAGE.to_owned());
        }
    }

    fn activate_overview(&mut self, cx: &mut Cx) {
        let table = self.table(cx);
        if let (Some(present_table), Some(mut panel)) = (
            table.borrow::<ResourceTable>(),
            self.ui
                .widget(cx, ids!(overview_panel))
                .borrow_mut::<OverviewPanel>(),
        ) {
            panel.sync_table(cx, &present_table, true);
        }
    }

    pub(super) fn sync_inventory_panels(&self, cx: &mut Cx) {
        if !matches!(self.view_mode, ViewMode::Overview | ViewMode::Tags) {
            return;
        }
        let table = self.table(cx);
        let Some(present_table) = table.borrow::<ResourceTable>() else {
            return;
        };
        if self.view_mode == ViewMode::Tags {
            if let Some(mut panel) = self
                .ui
                .widget(cx, ids!(tags_panel))
                .borrow_mut::<crate::tags::TagsPanel>()
            {
                panel.sync_table(cx, &present_table);
            }
            return;
        }
        if let Some(mut panel) = self
            .ui
            .widget(cx, ids!(overview_panel))
            .borrow_mut::<OverviewPanel>()
        {
            panel.sync_table(cx, &present_table, false);
        }
    }

    fn handle_tags_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(tags_show_all)).clicked(actions) {
            self.remember_location(cx);
            self.reset_filters(cx);
            return;
        }
        let tag = self
            .ui
            .widget(cx, ids!(tags_panel))
            .borrow_mut::<crate::tags::TagsPanel>()
            .and_then(|mut panel| panel.handle_actions(cx, actions));
        if let Some(present_tag) = tag {
            let mut filter = self.filter(cx);
            filter.refine_tag(present_tag);
            self.open_inventory_filter(cx, filter);
        }
    }

    fn handle_overview_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self
            .ui
            .button(cx, ids!(overview_browse_tags))
            .clicked(actions)
        {
            self.set_view_mode(cx, ViewMode::Tags);
            return;
        }
        if !self
            .table(cx)
            .borrow::<ResourceTable>()
            .is_some_and(|table| table.can_drill() && !table.more_pending())
        {
            return;
        }
        let action = self
            .ui
            .widget(cx, ids!(overview_panel))
            .borrow_mut::<OverviewPanel>()
            .and_then(|mut panel| panel.handle_actions(cx, actions));
        let Some(present_action) = action else {
            return;
        };
        let mut filter = self.filter(cx);
        match present_action {
            OverviewAction::Browse(facet) => {
                self.open_command_palette(cx, Some(facet));
                return;
            }
            OverviewAction::Tag(tag) => filter.refine_tag(tag),
            OverviewAction::Account(value) => filter.account = Some(value),
            OverviewAction::Region(value) => filter.region = Some(value),
            OverviewAction::Kind(value) => filter.kind = Some(value),
        }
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
            self.open_collection_region(cx, account, region);
        }
    }

    fn open_collection_region(&mut self, cx: &mut Cx, account: String, region: String) {
        let class = self.filter(cx).class;
        self.open_inventory_filter(
            cx,
            Filter {
                class,
                account: Some(account),
                region: Some(region),
                ..Filter::default()
            },
        );
    }

    pub(super) fn open_inventory_filter(&mut self, cx: &mut Cx, filter: Filter) {
        let reset_window = self.view_mode != ViewMode::Tags
            && (!matches!(self.view_mode, ViewMode::Table | ViewMode::Saved)
                || filter.query.starts_with("id="));
        if self.view_mode != ViewMode::Table || self.filter(cx) != filter {
            self.remember_location(cx);
        }
        self.show_mode(cx, ViewMode::Table);
        if reset_window {
            self.set_changed_within(cx, ChangedWithin::Any);
        }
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
        let Some(present_table) = table.borrow::<ResourceTable>() else {
            return;
        };
        let rows = present_table.loaded_rows();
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
        let reverse = self.ui.button(cx, ids!(path_reverse)).clicked(actions);
        if (reverse || self.ui.button(cx, ids!(path_run)).clicked(actions))
            && self.topology_path.can_search()
            && let Some(database) = self
                .worker_config
                .as_ref()
                .and_then(|config| config.database.as_deref())
        {
            self.comparison_path_queued = false;
            self.topology_overlay_hidden = false;
            let displaying_path = self.topology_graph().is_some();
            self.topology_impact.clear();
            if reverse {
                self.topology_path.reverse();
            }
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
        let can_trace = self.topology_path.can_search()
            && self
                .worker_config
                .as_ref()
                .is_some_and(|config| config.database.is_some());
        for action in [ids!(path_run), ids!(path_reverse)] {
            self.ui.button(cx, action).set_enabled(cx, can_trace);
        }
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
                |node| {
                    let name = cmdb_ui::naming::short_name(&node.title, &node.node.id);
                    format!("{label} · {name} · {}", node.node.region)
                },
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
pub(in crate::app) mod tests;
