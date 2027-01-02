mod paging;

use super::{App, Filter, ResourceTable};
use crate::dag::graph::DagGraph;
use crate::dag::widget::{DagEdgeAction, DagOpenAction, DagSelectAction, DagView};
use crate::data::{RecordClass, Row};
use crate::ontology::model::{
    KindDetails, KindRelation, OntologyModel, RelationSample, inventory_by_kind,
};
use crate::ontology::ui::{ACCOUNT_SCOPE, KindPanel, ReturnPoint, SchemaGraph, centered_schema};
use crate::ontology::ui::{
    ExploreDecision, NOT_LOADED_NOTE, PANEL_ROWS, RELATION_ROWS, Selection, count, ellipsize,
    explore_decision, find_kinds, friendly_kind, kind_title, link_caption, list_note, pair_lines,
    relation_choice, relation_count_unit, relation_key, relation_sources, relation_title,
    relations_of, sample_for, sample_pairs, schema_graph, selected_relation, status_text,
};
use crate::table::badge_colour;
use inventory_relationships::neighborhood::{IAM_ROLE, View as KindView};
use inventory_relationships::tags::TagQuery;
use makepad_widgets::{
    Actions, ButtonWidgetRefExt, Cx, LabelWidgetRefExt, LiveId, ScriptApply, ScriptMod,
    TextInputWidgetRefExt, Vec2d, ViewWidgetRefExt, ids, script_apply_eval,
};
use paging::{MEMBERS, TYPES};

type OntologyContext<'a> = (&'a OntologyModel, &'a str);

fn incomplete_suffix(truncated: bool) -> &'static str {
    if truncated { " · incomplete" } else { "" }
}

fn panel_switch_label(members: bool) -> &'static str {
    if members {
        "Relationships"
    } else {
        "Resources"
    }
}

fn relation_touches(model: &OntologyModel, slot: usize, center: &str) -> bool {
    model
        .relations
        .get(slot)
        .is_some_and(|relation| relation.from_kind == center || relation.to_kind == center)
}

fn resource_button_label(row: &Row, prefix: &str, paired: bool) -> String {
    let caption = compact_resource_name(row);
    if paired {
        let kind = crate::explore::panel::kind_label(&row.kind);
        format!("{prefix}{kind} · {caption}")
    } else {
        format!("{prefix}{caption}")
    }
}

macro_rules! paths {
    ($($id:ident),* $(,)?) => {
        [$(ids!($id)),*]
    };
}

const ROW_BOX: [&[LiveId]; PANEL_ROWS] = paths![
    ontology_row_0,
    ontology_row_1,
    ontology_row_2,
    ontology_row_3,
    ontology_row_4,
    ontology_row_5,
    ontology_row_6,
    ontology_row_7,
    ontology_row_8,
    ontology_row_9,
];

const ROW_TEXT: [&[LiveId]; PANEL_ROWS] = paths![
    ontology_text_0,
    ontology_text_1,
    ontology_text_2,
    ontology_text_3,
    ontology_text_4,
    ontology_text_5,
    ontology_text_6,
    ontology_text_7,
    ontology_text_8,
    ontology_text_9,
];

const ROW_EXPLORE: [&[LiveId]; PANEL_ROWS] = paths![
    ontology_explore_0,
    ontology_explore_1,
    ontology_explore_2,
    ontology_explore_3,
    ontology_explore_4,
    ontology_explore_5,
    ontology_explore_6,
    ontology_explore_7,
    ontology_explore_8,
    ontology_explore_9,
];

const ROW_DESTINATION: [&[LiveId]; PANEL_ROWS] = paths![
    ontology_destination_0,
    ontology_destination_1,
    ontology_destination_2,
    ontology_destination_3,
    ontology_destination_4,
    ontology_destination_5,
    ontology_destination_6,
    ontology_destination_7,
    ontology_destination_8,
    ontology_destination_9,
];

const TOP_ROW: [&[LiveId]; RELATION_ROWS] = paths![
    ontology_top_row_0,
    ontology_top_row_1,
    ontology_top_row_2,
    ontology_top_row_3,
    ontology_top_row_4,
    ontology_top_row_5,
    ontology_top_row_6,
    ontology_top_row_7,
    ontology_top_row_8,
    ontology_top_row_9,
    ontology_top_row_10,
    ontology_top_row_11,
];

const TOP_BUTTON: [&[LiveId]; RELATION_ROWS] = paths![
    ontology_top_0,
    ontology_top_1,
    ontology_top_2,
    ontology_top_3,
    ontology_top_4,
    ontology_top_5,
    ontology_top_6,
    ontology_top_7,
    ontology_top_8,
    ontology_top_9,
    ontology_top_10,
    ontology_top_11,
];

const TOP_COUNT: [&[LiveId]; RELATION_ROWS] = paths![
    ontology_top_count_0,
    ontology_top_count_1,
    ontology_top_count_2,
    ontology_top_count_3,
    ontology_top_count_4,
    ontology_top_count_5,
    ontology_top_count_6,
    ontology_top_count_7,
    ontology_top_count_8,
    ontology_top_count_9,
    ontology_top_count_10,
    ontology_top_count_11,
];

const TOP_LINE_CHARS: usize = 34;

const TOP_NAME: [&[LiveId]; RELATION_ROWS] = paths![
    ontology_top_name_0,
    ontology_top_name_1,
    ontology_top_name_2,
    ontology_top_name_3,
    ontology_top_name_4,
    ontology_top_name_5,
    ontology_top_name_6,
    ontology_top_name_7,
    ontology_top_name_8,
    ontology_top_name_9,
    ontology_top_name_10,
    ontology_top_name_11,
];
const REL_BOX: [&[LiveId]; RELATION_ROWS] = paths![
    ontology_relation_row_0_box,
    ontology_relation_row_1_box,
    ontology_relation_row_2_box,
    ontology_relation_row_3_box,
    ontology_relation_row_4_box,
    ontology_relation_row_5_box,
    ontology_relation_row_6_box,
    ontology_relation_row_7_box,
    ontology_relation_row_8_box,
    ontology_relation_row_9_box,
    ontology_relation_row_10_box,
    ontology_relation_row_11_box,
];

const REL_NAME: [&[LiveId]; RELATION_ROWS] = paths![
    ontology_relation_name_0,
    ontology_relation_name_1,
    ontology_relation_name_2,
    ontology_relation_name_3,
    ontology_relation_name_4,
    ontology_relation_name_5,
    ontology_relation_name_6,
    ontology_relation_name_7,
    ontology_relation_name_8,
    ontology_relation_name_9,
    ontology_relation_name_10,
    ontology_relation_name_11,
];

const REL_BUTTON: [&[LiveId]; RELATION_ROWS] = paths![
    ontology_relation_row_0,
    ontology_relation_row_1,
    ontology_relation_row_2,
    ontology_relation_row_3,
    ontology_relation_row_4,
    ontology_relation_row_5,
    ontology_relation_row_6,
    ontology_relation_row_7,
    ontology_relation_row_8,
    ontology_relation_row_9,
    ontology_relation_row_10,
    ontology_relation_row_11,
];

const REL_COUNT: [&[LiveId]; RELATION_ROWS] = paths![
    ontology_relation_count_0,
    ontology_relation_count_1,
    ontology_relation_count_2,
    ontology_relation_count_3,
    ontology_relation_count_4,
    ontology_relation_count_5,
    ontology_relation_count_6,
    ontology_relation_count_7,
    ontology_relation_count_8,
    ontology_relation_count_9,
    ontology_relation_count_10,
    ontology_relation_count_11,
];

fn compact_resource_name(row: &Row) -> String {
    let name = cmdb_ui::naming::short_name(&row.name, &row.id);
    if name.chars().count() <= 36 {
        let label = ontology_resource_label(row);
        return if label.chars().count() <= 40 {
            label
        } else {
            name.into_owned()
        };
    }
    let prefix: String = name.chars().take(15).collect();
    let tail = name
        .char_indices()
        .rev()
        .nth(16)
        .map_or(0, |(index, _)| index);
    format!("{prefix}…{}", name.get(tail..).unwrap_or(""))
}

fn ontology_resource_label(row: &Row) -> String {
    let name = cmdb_ui::naming::short_name(&row.name, &row.id);
    if row.id.is_empty() || name == row.id || row.id.starts_with("arn:") {
        format!("{name} · {}", row.region)
    } else {
        format!("{name} · {}", row.id)
    }
}

impl App {
    pub(super) fn start_ontology_pass(&mut self, cx: &mut Cx) {
        self.sync_ontology_mode_controls(cx);
        if crate::data::deployed_only() {
            self.start_deployed_ontology_pass(cx);
            return;
        }
        self.ontology.requested = true;
        self.ontology.refresh_pending = false;
        self.ontology.loading = true;
        self.ontology.error = None;
        let widget = self.table(cx);
        let Some(table) = widget.borrow::<ResourceTable>() else {
            return;
        };
        if let Some(error) = table.inventory_error().or_else(|| {
            table
                .estate_error()
                .filter(|_| table.estate().records.is_empty())
        }) {
            let owned_error = error.to_owned();
            drop(table);
            self.ontology.loading = false;
            self.ontology.model = None;
            self.ontology.details.clear();
            self.ontology.directory = None;
            self.ontology.samples.clear();
            self.ontology.prune_selection();
            self.ontology.error = Some(format!("Inventory unavailable · {owned_error}"));
            self.sync_ontology(cx);
            return;
        }
        if !table.estate_loaded() || !table.can_drill() {
            drop(table);
            self.ontology.refresh_pending = true;
            self.sync_ontology(cx);
            return;
        }
        let (counts, details) = inventory_by_kind(&table.estate().records, table.record_class());
        drop(table);
        if self.ontology.details != details {
            self.ontology.model = None;
            self.ontology.details = details;
        }
        let started = match self.worker.as_ref() {
            Some(worker) => worker.ontology(counts).map_err(String::from),
            None => Err(String::from("The database is not connected yet")),
        };
        if let Err(error) = started {
            self.ontology.loading = false;
            self.ontology.error = Some(format!("Couldn't read relationships · {error}"));
        }
        self.sync_ontology(cx);
    }

    fn sync_ontology_mode_controls(&self, cx: &mut Cx) {
        self.ui
            .widget(cx, ids!(ontology_tags))
            .set_visible(cx, crate::data::deployed_only());
        self.ui.button(cx, ids!(ontology_tags)).set_text(
            cx,
            if self.tag_mode {
                "Dependencies"
            } else {
                "Shared tags"
            },
        );
        self.ui
            .widget(cx, ids!(ontology_tag_search))
            .set_visible(cx, self.tag_mode);
    }

    fn start_deployed_ontology_pass(&mut self, cx: &mut Cx) {
        let filter = self.tag_mode.then(|| self.tag_query.clone());
        if self.ontology.tag_filter != filter {
            self.reset_ontology_filter(cx);
            self.ontology.tag_filter = filter;
        }
        self.ontology.requested = true;
        let table = self.table(cx);
        let Some(present_table) = table.borrow::<ResourceTable>() else {
            return;
        };
        let estate = present_table.estate();
        let (model, directory) = if self.tag_mode {
            super::tag_schema::project(estate, &self.tag_query)
        } else {
            super::tag_schema::dependencies(estate)
        };
        let error = present_table.estate_error().map(str::to_owned);
        self.ontology.directory = Some((std::sync::Arc::clone(&estate.nodes), directory));
        drop(present_table);
        self.apply_ontology_event(cx, model, Vec::new(), error);
    }

    pub(super) fn activate_ontology(&mut self, cx: &mut Cx) {
        if self.ontology.requested && !crate::data::deployed_only() {
            self.sync_ontology(cx);
        } else {
            self.start_ontology_pass(cx);
        }
    }

    pub(super) fn refresh_ontology(&mut self, _cx: &mut Cx) {
        if self.ontology.requested {
            self.ontology.refresh_pending = true;
        }
    }

    pub(super) fn start_pending_ontology(&mut self, cx: &mut Cx) {
        if self.ontology.refresh_pending {
            self.ontology.refresh_pending = false;
            self.start_ontology_pass(cx);
        }
    }

    pub(super) fn apply_ontology_event(
        &mut self,
        cx: &mut Cx,
        model: OntologyModel,
        samples: Vec<RelationSample>,
        error: Option<String>,
    ) {
        self.ontology.loading = false;
        match error {
            Some(present_error) => {
                self.ontology.error = Some(present_error);
                self.ontology.model = None;
                self.ontology.details.clear();
                self.ontology.directory = None;
                self.ontology.samples.clear();
                self.ontology.prune_selection();
            }
            None => {
                self.ontology.error = None;
                self.ontology.model = Some(model.into());
                self.ontology.samples = samples;
                self.refresh_kind_matches(cx);
            }
        }
        self.ontology.prune_selection();
        self.initialize_ontology_selection(cx);
        self.sync_ontology(cx);
    }

    fn initialize_ontology_selection(&mut self, cx: &mut Cx) {
        if self.ontology.selection.kind.is_some() {
            return;
        }
        self.ontology.selection.kind = self.kind_center().map(|node| node.kind.clone());
        self.ontology.panel = KindPanel::Connections;
        self.ontology.return_selection = None;
        self.clear_member_search(cx);
    }

    fn kind_center(&self) -> Option<&crate::ontology::model::KindNode> {
        if self.tag_mode || !crate::data::deployed_only() {
            return None;
        }
        self.ontology.view.center(self.ontology.model.as_ref()?)
    }

    fn ontology_schema(&self, cx: &mut Cx) -> SchemaGraph {
        let Some(model) = self.ontology.model.as_ref() else {
            return SchemaGraph::default();
        };
        let Some(center) = self.kind_center() else {
            return schema_graph(model, &self.ontology.details);
        };
        let widget = self.table(cx);
        let Some(table) = widget.borrow::<ResourceTable>() else {
            return schema_graph(model, &self.ontology.details);
        };
        let accounts = table
            .estate()
            .nodes
            .iter()
            .filter(|row| row.kind == center.kind && !row.account.is_empty())
            .map(|row| row.account.as_str())
            .collect();
        centered_schema(
            model,
            center,
            &accounts,
            self.ontology
                .directory
                .as_ref()
                .map(|(_, directory)| directory),
            &self.ontology.details,
        )
    }

    fn center_ontology_on(&mut self, cx: &mut Cx, kind: String) {
        if kind == ACCOUNT_SCOPE {
            self.open_account_scope(cx);
            return;
        }
        if !self.kind_center().is_some_and(|node| node.kind == kind) {
            self.remember_location(cx);
        }
        self.clear_kind_search(cx);
        self.ontology.view = KindView::Around(kind.clone());
        self.select_ontology_kind(cx, Some(kind));
        if let Some(mut dag) = self
            .ui
            .widget(cx, ids!(ontology_canvas))
            .borrow_mut::<DagView>()
        {
            dag.clear_focus(cx);
            dag.fit_graph(cx);
        }
    }

    fn open_account_scope(&mut self, cx: &mut Cx) {
        if let Some(kind) = self.kind_center().map(|node| node.kind.clone()) {
            self.open_ontology_kind(cx, kind);
        }
    }

    fn ontology_status_text(
        &self,
        model: &OntologyModel,
        schema: &crate::ontology::ui::SchemaGraph,
        centered: Option<&str>,
    ) -> String {
        let mut text = self.ontology_base_status(model, schema, centered);
        if self.tag_mode {
            text.push_str(incomplete_suffix(model.truncated));
        }
        if schema.undrawn_relations > 0 {
            text.push_str(&format!(
                " · {} relationship types not drawn",
                count(schema.undrawn_relations)
            ));
        }
        text
    }

    fn ontology_base_status(
        &self,
        model: &OntologyModel,
        schema: &crate::ontology::ui::SchemaGraph,
        centered: Option<&str>,
    ) -> String {
        if self.tag_mode && model.kinds.is_empty() {
            return crate::dag::estate::empty_tags(&self.tag_query).to_owned();
        }
        if self.tag_mode {
            let tags = model
                .kinds
                .iter()
                .filter(|k| super::tag_schema::filter(&k.kind).is_some())
                .count();
            return format!(
                "{} · {} · {}",
                cmdb_ui::naming::items(model.kinds.len().saturating_sub(tags), "type", "types"),
                cmdb_ui::naming::items(tags, "tag", "tags"),
                cmdb_ui::naming::items(model.edges_scanned, "membership", "memberships")
            );
        }
        if let Some(center) = centered {
            let name = friendly_kind(center);
            let types = cmdb_ui::naming::items(
                schema.relation_of_edge.len(),
                "relationship type",
                "relationship types",
            );
            let suffix = incomplete_suffix(model.truncated);
            return format!("{name} · {types}{suffix}");
        }
        status_text(model)
    }

    pub(super) fn sync_ontology(&mut self, cx: &mut Cx) {
        let schema = self.ontology_schema(cx);
        let centered = self.kind_center().map(|node| node.kind.clone());
        self.sync_ontology_controls(cx, &schema, centered.as_deref());
        let status = self.ontology_status(&schema, centered.as_deref());
        self.ui
            .label(cx, ids!(ontology_status))
            .set_text(cx, &status);
        let selected = self.ontology.selection.kind.clone();
        let selected_edge = self.selected_schema_edge(&schema.relation_of_edge);
        self.sync_ontology_canvas(cx, schema.graph, selected, selected_edge);
        self.sync_ontology_panel(cx);
    }

    fn sync_ontology_controls(&self, cx: &mut Cx, schema: &SchemaGraph, centered: Option<&str>) {
        let focused = schema.graph.kind_center().is_some();
        let allow_focus = !self.tag_mode && crate::data::deployed_only();
        let roles = self
            .ontology
            .model
            .as_ref()
            .is_some_and(|model| model.kinds.iter().any(|kind| kind.kind == IAM_ROLE));
        self.ui
            .widget(cx, ids!(ontology_lens))
            .set_visible(cx, allow_focus && focused);
        self.ui
            .widget(cx, ids!(ontology_roles))
            .set_visible(cx, allow_focus && roles && centered != Some(IAM_ROLE));
        self.ui.widget(cx, ids!(ontology_center_kind)).set_visible(
            cx,
            allow_focus
                && self.ontology.selection.kind.is_some()
                && centered != self.ontology.selection.kind.as_deref(),
        );
    }

    fn ontology_status(&self, schema: &SchemaGraph, centered: Option<&str>) -> String {
        match (
            &self.ontology.error,
            self.ontology.loading,
            &self.ontology.model,
        ) {
            (Some(error), _, _) => error.clone(),
            (None, true, _) => String::from("Reading relationships…"),
            (None, false, Some(model)) => self.ontology_status_text(model, schema, centered),
            (None, false, None) => String::new(),
        }
    }

    fn sync_ontology_canvas(
        &mut self,
        cx: &mut Cx,
        graph: DagGraph,
        selected: Option<String>,
        selected_edge: Option<usize>,
    ) {
        let pair = self.ontology_highlight_pair(&graph);
        let marks: Vec<usize> = self
            .ontology
            .find_matches
            .iter()
            .filter_map(|kind| graph.index_of(kind))
            .collect();
        let canvas = self.ui.widget(cx, ids!(ontology_canvas));
        if let Some(mut dag) = canvas.borrow_mut::<DagView>() {
            dag.set_dag(cx, graph);
            let kept = selected
                .as_deref()
                .is_some_and(|kind| dag.selected_id() == Some(kind) || dag.select_id(cx, kind));
            if !kept {
                dag.clear_selection(cx);
            }
            dag.select_edge(cx, selected_edge);
            dag.set_highlight_pair(cx, pair);
            dag.set_marked(cx, &marks);
        }
    }

    fn ontology_highlight_pair(&self, graph: &DagGraph) -> Option<(usize, usize)> {
        let model = self.ontology.model.as_ref()?;
        let relation = selected_relation(model, &self.ontology.selection)?;
        let from = graph.index_of(&relation.from_kind)?;
        let to = graph.index_of(&relation.to_kind)?;
        Some((from, to))
    }

    fn show_ontology_model_missing(&mut self, cx: &mut Cx) {
        self.ui
            .label(cx, ids!(ontology_kind_title))
            .set_text(cx, "");
        self.ui
            .label(cx, ids!(ontology_relation_title))
            .set_text(cx, "");
        self.ui
            .widget(cx, ids!(ontology_swatch))
            .set_visible(cx, false);
        self.set_ontology_summary(cx, None);
        self.set_ontology_relations(cx, None, &[]);
        self.set_ontology_rows(cx, &[], Vec::new(), Vec::new());
    }

    fn show_ontology_kind_overview(&mut self, cx: &mut Cx, model: &OntologyModel) {
        self.ui.label(cx, ids!(ontology_kind_title)).set_text(
            cx,
            if self.tag_mode {
                "Shared tag coverage"
            } else {
                "Relationship overview"
            },
        );
        self.ui
            .label(cx, ids!(ontology_relation_title))
            .set_text(cx, self.ontology_overview_hint());
        self.ui
            .widget(cx, ids!(ontology_swatch))
            .set_visible(cx, false);
        self.set_ontology_summary(cx, Some(model));
        self.set_ontology_relations(cx, None, &[]);
        self.set_ontology_rows(cx, &[], Vec::new(), Vec::new());
    }

    fn ontology_overview_hint(&self) -> &'static str {
        if self.tag_mode {
            return "Select a tag to see its deployed resources.";
        }
        if crate::data::deployed_only() {
            return "Choose a relationship to see both endpoints.";
        }
        "Select a type to see what’s connected. Metadata describes resources, not separate deployments."
    }

    fn sync_ontology_panel(&mut self, cx: &mut Cx) {
        self.reset_ontology_panel(cx);
        let Some(model) = self.ontology.model.clone() else {
            self.show_ontology_model_missing(cx);
            return;
        };
        let Some(kind) = self.ontology.selection.kind.clone() else {
            self.show_ontology_kind_overview(cx, &model);
            return;
        };
        self.show_selected_ontology_kind(cx, &model, &kind);
    }

    fn reset_ontology_panel(&mut self, cx: &mut Cx) {
        self.sync_back(cx);
        self.ui
            .widget(cx, ids!(ontology_note))
            .set_visible(cx, false);
        self.set_list_note(cx, None);
        self.ui
            .widget(cx, ids!(ontology_back))
            .set_visible(cx, self.ontology.selection.relation.is_some());
        TYPES.hide(&self.ui, cx);
        MEMBERS.hide(&self.ui, cx);
        self.ui
            .widget(cx, ids!(ontology_toggle_members))
            .set_visible(cx, false);
        if self.ontology.selection.kind.is_none() || self.ontology.directory.is_none() {
            self.ui
                .widget(cx, ids!(ontology_member_search))
                .set_visible(cx, false);
        }
        for id in [
            ids!(ontology_show_inventory),
            ids!(ontology_show_metadata),
            ids!(ontology_show_unknown),
        ] {
            self.ui.widget(cx, id).set_visible(cx, false);
        }
    }

    fn show_selected_ontology_kind(&mut self, cx: &mut Cx, model: &OntologyModel, kind: &str) {
        self.set_ontology_summary(cx, None);
        let node = model.kinds.iter().find(|node| node.kind == kind);
        let details = self.ontology.details.get(kind).copied().unwrap_or_default();
        let resources = node.map_or(0, |inner_node| inner_node.resources);
        let primary = details.inventory_class(resources);
        let linked = self.linked_center(kind).and_then(|center| {
            let (_, directory) = self.ontology.directory.as_ref()?;
            Some(directory.linked(center, kind).len())
        });
        let title = match (node, linked) {
            (Some(present_node), Some(members)) => crate::ontology::ui::with_counts(
                format!(
                    "{} · {} of {} linked",
                    friendly_kind(kind),
                    count(members),
                    count(present_node.resources)
                ),
                details,
            ),
            _ => node.map_or_else(
                || kind.to_owned(),
                |matched_node| kind_title(matched_node, details),
            ),
        };
        self.paint_ontology_kind_heading(cx, kind, &title);
        let chosen_relation = selected_relation(model, &self.ontology.selection);
        let inventory_label = self.ontology_inventory_label(
            primary,
            linked.is_some(),
            chosen_relation.is_some(),
            &details,
        );
        self.sync_ontology_inventory_controls(cx, primary, &details, inventory_label);
        let context = (model, kind);
        match chosen_relation {
            Some(relation) => self.show_ontology_relation_panel(cx, kind, relation),
            None => self.show_ontology_kind_panel(cx, &context, resources, details),
        }
    }

    fn paint_ontology_kind_heading(&mut self, cx: &mut Cx, kind: &str, title: &str) {
        self.ui
            .label(cx, ids!(ontology_kind_title))
            .set_text(cx, title);
        let colour = badge_colour(kind);
        self.ui
            .widget(cx, ids!(ontology_swatch))
            .set_visible(cx, true);
        let mut swatch = self.ui.view(cx, ids!(ontology_swatch));
        script_apply_eval!(cx, swatch, {draw_bg +: {color: #(colour)}});
        swatch.redraw(cx);
    }

    fn ontology_inventory_label(
        &self,
        primary: Option<RecordClass>,
        linked: bool,
        has_relation: bool,
        details: &KindDetails,
    ) -> &'static str {
        match primary {
            Some(RecordClass::Excluded) => "Show Metadata",
            Some(RecordClass::Unknown) => "Show Unclassified",
            _ if !self.tag_mode && (linked || has_relation) => "All of this kind in Inventory",
            _ if details.metadata > 0 || details.unclassified > 0 => "Show Resources",
            _ => "Show in Inventory",
        }
    }

    fn sync_ontology_inventory_controls(
        &mut self,
        cx: &mut Cx,
        primary: Option<RecordClass>,
        details: &KindDetails,
        inventory_label: &str,
    ) {
        let inventory = self.ui.button(cx, ids!(ontology_show_inventory));
        inventory.set_visible(cx, primary.is_some());
        inventory.set_text(cx, inventory_label);
        self.ui
            .widget(cx, ids!(ontology_show_metadata))
            .set_visible(
                cx,
                details.metadata > 0 && primary != Some(RecordClass::Excluded),
            );
        self.ui.widget(cx, ids!(ontology_show_unknown)).set_visible(
            cx,
            details.unclassified > 0 && primary != Some(RecordClass::Unknown),
        );
    }

    fn show_ontology_relation_panel(&mut self, cx: &mut Cx, kind: &str, relation: &KindRelation) {
        self.set_ontology_relations(cx, None, &[]);
        let mut text = relation_title(relation);
        for line in relation_sources(relation) {
            text.push('\n');
            text.push_str(&line);
        }
        let caption = self.ui.label(cx, ids!(ontology_relation_title));
        caption.set_text(cx, &text);
        caption.set_visible(cx, true);
        if self.deployed_ontology_rows(cx, kind, Some(relation)) {
            return;
        }
        let sample = sample_for(&self.ontology.samples, relation);
        let lines = pair_lines(sample);
        let note = list_note(lines.len(), relation.count, "pairs");
        let (sources, destinations) = self.ontology_pair_targets(cx, sample);
        self.set_ontology_rows(cx, &lines, sources, destinations);
        self.set_list_note(cx, note);
    }

    fn show_ontology_kind_panel(
        &mut self,
        cx: &mut Cx,
        context: &OntologyContext<'_>,
        resources: usize,
        details: KindDetails,
    ) {
        let (model, kind) = *context;
        let related = self.panel_relations(model, kind);
        let can_switch = !related.is_empty() && self.ontology.directory.is_some();
        let members = can_switch && self.ontology.panel == KindPanel::Members;
        let switch = self.ui.button(cx, ids!(ontology_toggle_members));
        switch.set_visible(cx, can_switch);
        if can_switch {
            switch.set_text(cx, panel_switch_label(members));
        }
        self.show_kind_relation_list(cx, context, &related, members);
        let description = self.kind_panel_description(members, resources, &details, &related);
        let caption = self.ui.label(cx, ids!(ontology_relation_title));
        caption.set_text(cx, description);
        caption.set_visible(cx, !description.is_empty());
        if self.deployed_ontology_rows(cx, kind, None) {
            return;
        }
        self.show_kind_resource_rows(cx, kind, resources);
    }

    fn show_kind_relation_list(
        &mut self,
        cx: &mut Cx,
        context: &OntologyContext<'_>,
        related: &[usize],
        members: bool,
    ) {
        if members || related.is_empty() {
            self.set_ontology_relations(cx, None, &[]);
            return;
        }
        let range = TYPES.show(
            &self.ui,
            cx,
            related.len(),
            &mut self.ontology.relation_page,
        );
        self.set_ontology_relations(cx, Some(context), related.get(range).unwrap_or_default());
    }

    fn kind_panel_description(
        &self,
        members: bool,
        resources: usize,
        details: &KindDetails,
        related: &[usize],
    ) -> &'static str {
        if members {
            return "Choose a resource to explore its connections.";
        }
        if resources > 0 && (details.metadata > 0 || details.unclassified > 0) {
            return "The deployed resource count excludes metadata and unclassified items.";
        }
        if resources == 0 && details.metadata > 0 {
            return "Metadata includes versions, settings and defaults. These aren’t separate deployed resources.";
        }
        if resources == 0 && details.unclassified > 0 {
            return "CMDB couldn’t tell whether these items are Resources or Metadata.";
        }
        if resources == 0 && details.unreadable > 0 {
            return "These records couldn’t be read. Their resource count is unknown.";
        }
        if resources == 0 && details.hidden > 0 {
            return "The name filter hides these resources. Their connections are still shown.";
        }
        if resources == 0 {
            return "This type appears in a relationship, but has no matching record in this inventory.";
        }
        if related.is_empty() {
            return "No relationships observed in this scope.";
        }
        if self.tag_mode {
            return "Choose a tag or type to see its members.";
        }
        ""
    }

    fn show_kind_resource_rows(&mut self, cx: &mut Cx, kind: &str, resources: usize) {
        if resources == 0 {
            self.set_ontology_rows(cx, &[], Vec::new(), Vec::new());
            return;
        }
        let (next_resources, total) = self.ontology_resources(cx, kind);
        let lines: Vec<String> = next_resources.iter().map(ontology_resource_label).collect();
        let note = list_note(lines.len(), total, "resources");
        self.set_ontology_rows(
            cx,
            &lines,
            next_resources.into_iter().map(Some).collect(),
            Vec::new(),
        );
        self.set_list_note(cx, note);
    }

    fn set_ontology_summary(&mut self, cx: &mut Cx, model: Option<&OntologyModel>) {
        let visible = model.is_some() && self.ontology.selection.kind.is_none();
        self.ui
            .widget(cx, ids!(ontology_top))
            .set_visible(cx, visible);
        self.ui
            .label(cx, ids!(ontology_top_count_unit))
            .set_text(cx, relation_count_unit(self.tag_mode));
        let Some(present_model) = model.filter(|_| visible) else {
            return;
        };
        let start = TYPES
            .show(
                &self.ui,
                cx,
                present_model.relations.len(),
                &mut self.ontology.relation_page,
            )
            .start;
        for (slot, (((row, button), name), count_label)) in TOP_ROW
            .iter()
            .zip(TOP_BUTTON.iter())
            .zip(TOP_NAME.iter())
            .zip(TOP_COUNT.iter())
            .enumerate()
        {
            let relation = present_model.relations.get(start.saturating_add(slot));
            self.ui.widget(cx, row).set_visible(cx, relation.is_some());
            let Some(present_relation) = relation else {
                continue;
            };
            let tag = super::tag_schema::filter(&present_relation.to_kind);
            let line = if tag.is_some() {
                friendly_kind(&present_relation.from_kind)
            } else {
                format!(
                    "{} → {}",
                    friendly_kind(&present_relation.from_kind),
                    friendly_kind(&present_relation.to_kind)
                )
            };
            self.ui
                .button(cx, button)
                .set_text(cx, &ellipsize(&line, TOP_LINE_CHARS));
            let caption = tag
                .as_ref()
                .map(|item_tag| {
                    format!(
                        "{}={}",
                        item_tag.key,
                        item_tag.value.as_deref().unwrap_or_default()
                    )
                })
                .unwrap_or_else(|| link_caption(&present_relation.relation));
            self.ui.button(cx, name).set_text(cx, &caption);
            self.ui
                .label(cx, count_label)
                .set_text(cx, &count(present_relation.count));
        }
        self.set_note_label(cx, ids!(ontology_top_note), None);
    }

    fn set_ontology_relations(
        &mut self,
        cx: &mut Cx,
        context: Option<&OntologyContext<'_>>,
        shown: &[usize],
    ) {
        let visible = context.is_some();
        self.ui
            .widget(cx, ids!(ontology_relations))
            .set_visible(cx, visible);
        if !visible {
            return;
        }
        self.ui
            .label(cx, ids!(ontology_relation_count_unit))
            .set_text(cx, relation_count_unit(self.tag_mode));
        let rows = REL_BOX
            .iter()
            .zip(REL_NAME.iter())
            .zip(REL_BUTTON.iter().zip(REL_COUNT.iter()));
        for (slot, ((row, name), (button, count_label))) in rows.enumerate() {
            let relation = context.and_then(|(model, _)| {
                shown
                    .get(slot)
                    .and_then(|&index| model.relations.get(index))
            });
            self.ui.widget(cx, row).set_visible(cx, relation.is_some());

            if let (Some(present_relation), Some((_, kind))) = (relation, context) {
                let caption = super::tag_schema::filter(&present_relation.to_kind)
                    .map(|tag| format!("{}={}", tag.key, tag.value.unwrap_or_default()))
                    .unwrap_or_else(|| link_caption(&present_relation.relation));
                self.ui.button(cx, name).set_text(cx, &caption);
                self.ui
                    .button(cx, button)
                    .set_text(cx, &relation_choice(present_relation, kind));
                self.ui
                    .label(cx, count_label)
                    .set_text(cx, &count(present_relation.count));
            }
        }
        self.set_note_label(cx, ids!(ontology_relations_note), None);
    }

    fn ontology_resources(&self, cx: &mut Cx, kind: &str) -> (Vec<Row>, usize) {
        let table = self.table(cx);
        let Some(present_table) = table.borrow::<ResourceTable>() else {
            return (Vec::new(), 0);
        };
        let tag = super::tag_schema::filter(kind);
        let query = TagQuery::new(&self.tag_query);
        let mut seen = std::collections::BTreeSet::new();
        let matching = present_table
            .estate()
            .nodes
            .iter()
            .filter(|row| {
                let Some(present_tag) = &tag else {
                    return row.kind == kind && (!self.tag_mode || query.includes(*row));
                };
                row.tags.iter().any(|t| {
                    t.key == present_tag.key && Some(&t.value) == present_tag.value.as_ref()
                })
            })
            .filter(|row| {
                seen.insert((
                    row.account.as_str(),
                    row.region.as_str(),
                    row.kind.as_str(),
                    row.id.as_str(),
                ))
            });
        let mut total = 0usize;
        let mut shown = Vec::new();
        for row in matching {
            total = total.saturating_add(1);
            if shown.len() < PANEL_ROWS {
                shown.push(row.clone());
            }
        }
        (shown, total)
    }

    fn set_list_note(&mut self, cx: &mut Cx, note: Option<String>) {
        self.set_note_label(cx, ids!(ontology_list_note), note);
    }

    fn set_note_label(&mut self, cx: &mut Cx, id: &[LiveId], note: Option<String>) {
        self.ui
            .label(cx, id)
            .set_text(cx, note.as_deref().unwrap_or(""));
        self.ui.widget(cx, id).set_visible(cx, note.is_some());
    }

    fn ontology_pair_targets(
        &self,
        cx: &mut Cx,
        sample: Option<&RelationSample>,
    ) -> (Vec<Option<Row>>, Vec<Option<Row>>) {
        let table = self.table(cx);
        let Some(present_table) = table.borrow::<ResourceTable>() else {
            return (Vec::new(), Vec::new());
        };
        sample_pairs(sample)
            .into_iter()
            .take(PANEL_ROWS)
            .map(|(from, to)| {
                (
                    present_table.row_for_node(from),
                    present_table.row_for_node(to),
                )
            })
            .unzip()
    }

    fn set_resource_buttons(
        &self,
        cx: &mut Cx,
        index: usize,
        source: Option<&Row>,
        target: Option<&Row>,
    ) {
        for (ids, resource, prefix) in [
            (&ROW_EXPLORE, source, ""),
            (&ROW_DESTINATION, target, "→  "),
        ] {
            let Some(id) = ids.get(index) else {
                continue;
            };
            let button = self.ui.button(cx, id);
            button.set_visible(cx, resource.is_some());
            if let Some(row) = resource {
                let label =
                    resource_button_label(row, prefix, source.is_some() && target.is_some());
                button.set_text(cx, &label);
            }
        }
    }

    fn set_ontology_rows(
        &mut self,
        cx: &mut Cx,
        lines: &[String],
        targets: Vec<Option<Row>>,
        destinations: Vec<Option<Row>>,
    ) {
        for (index, (boxed, text)) in ROW_BOX.iter().zip(ROW_TEXT).enumerate() {
            let source = targets.get(index).and_then(Option::as_ref);
            let target = destinations.get(index).and_then(Option::as_ref);
            let line = lines.get(index).filter(|_| {
                source.is_none() || target.is_none() && self.ontology.selection.relation.is_some()
            });
            self.ui
                .widget(cx, boxed)
                .set_visible(cx, line.is_some() || source.is_some() || target.is_some());
            self.ui.widget(cx, text).set_visible(cx, line.is_some());
            if let Some(present_line) = line {
                self.ui.label(cx, text).set_text(cx, present_line);
            }
            self.set_resource_buttons(cx, index, source, target);
        }
        self.ontology.targets = targets;
        self.ontology.destinations = destinations;
        self.ui
            .widget(cx, ids!(ontology_rows))
            .set_visible(cx, self.ontology.selection.kind.is_some());
    }

    fn fit_ontology_graph_if_clicked(&mut self, cx: &mut Cx, actions: &Actions) {
        if !self.ui.button(cx, ids!(ontology_fit)).clicked(actions) {
            return;
        }
        if let Some(mut dag) = self
            .ui
            .widget(cx, ids!(ontology_canvas))
            .borrow_mut::<DagView>()
        {
            dag.fit_graph(cx);
        }
    }

    fn handle_ontology_canvas(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let (opened, edge_slot, kind) = self.ontology_canvas_events(cx, actions);
        if let Some(Some(present_kind)) = opened {
            self.open_or_center_kind(cx, present_kind);
            return true;
        }
        if let Some(slot) = edge_slot {
            self.handle_ontology_edge_slot(cx, slot);
            return true;
        }
        if let Some(id) = kind {
            self.handle_ontology_kind_pick(cx, id);
        }
        false
    }

    fn ontology_canvas_events(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
    ) -> (
        Option<Option<String>>,
        Option<usize>,
        Option<Option<String>>,
    ) {
        let canvas = self.ui.widget(cx, ids!(ontology_canvas));
        let mut edge_slot = None;
        let mut kind = None;
        let mut opened = None;
        for item in canvas.filter_actions(actions) {
            if let Some(open) = item.action.downcast_ref::<DagOpenAction>() {
                opened = Some(open.id.clone());
            }
            if let Some(edge) = item.action.downcast_ref::<DagEdgeAction>()
                && let Some(slot) = edge.slot
            {
                edge_slot = Some(slot);
            }
            if let Some(select) = item.action.downcast_ref::<DagSelectAction>() {
                kind = Some(select.id.clone());
            }
        }
        (opened, edge_slot, kind)
    }

    fn open_or_center_kind(&mut self, cx: &mut Cx, present_kind: String) {
        if self.tag_mode || !crate::data::deployed_only() {
            self.open_ontology_kind(cx, present_kind);
        } else {
            self.center_ontology_on(cx, present_kind);
        }
    }

    fn handle_ontology_edge_slot(&mut self, cx: &mut Cx, slot: usize) {
        let schema = self.ontology_schema(cx);
        if let Some(&index) = schema.relation_of_edge.get(slot) {
            self.select_relation(cx, index);
        } else if schema.graph.kind_center().is_some() {
            self.open_account_scope(cx);
        }
    }

    fn handle_ontology_kind_pick(&mut self, cx: &mut Cx, id: Option<String>) {
        if id.as_deref() == Some(ACCOUNT_SCOPE) {
            self.open_account_scope(cx);
        } else {
            let selection = id.or_else(|| self.kind_center().map(|node| node.kind.clone()));
            self.select_ontology_kind(cx, selection);
        }
    }

    pub(super) fn handle_ontology_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.handle_ontology_navigation(cx, actions) {
            return;
        }
        self.fit_ontology_graph_if_clicked(cx, actions);
        if let Some(query) = self.ui.text_input(cx, ids!(ontology_find)).changed(actions) {
            self.find_ontology_kind(cx, &query);
        }
        if self
            .ui
            .text_input(cx, ids!(ontology_find))
            .returned(actions)
            .is_some()
        {
            self.cycle_ontology_match(cx);
        }
        if self.handle_ontology_canvas(cx, actions) {
            return;
        }
        if self.handle_ontology_inventory_actions(cx, actions) {
            return;
        }
        self.handle_ontology_relation_actions(cx, actions);
    }

    fn handle_ontology_navigation(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        if let Some(query) = self
            .ui
            .text_input(cx, ids!(ontology_member_search))
            .changed(actions)
        {
            self.ontology.resource_query = query;
            self.ontology.resource_page = 0;
            self.sync_ontology_panel(cx);
            return true;
        }
        if self.handle_ontology_pages(cx, actions) {
            return true;
        }
        if self
            .ui
            .button(cx, ids!(ontology_toggle_members))
            .clicked(actions)
        {
            self.ontology.panel = match self.ontology.panel {
                KindPanel::Connections => KindPanel::Members,
                KindPanel::Members => KindPanel::Connections,
            };
            self.reset_panel_scroll(cx);
            self.sync_ontology_panel(cx);
            return true;
        }
        if self.handle_tag_controls(cx, actions, false) {
            self.start_ontology_pass(cx);
            return true;
        }
        if self.ui.button(cx, ids!(ontology_lens)).clicked(actions) {
            self.remember_location(cx);
            self.clear_kind_search(cx);
            self.ontology.view = KindView::All;
            self.select_ontology_kind(cx, None);
            return true;
        }
        if self.ui.button(cx, ids!(ontology_roles)).clicked(actions) {
            self.center_ontology_on(cx, IAM_ROLE.to_owned());
            return true;
        }
        if self
            .ui
            .button(cx, ids!(ontology_center_kind))
            .clicked(actions)
            && let Some(kind) = self.ontology.selection.kind.clone()
        {
            self.center_ontology_on(cx, kind);
            return true;
        }
        false
    }

    fn handle_ontology_inventory_actions(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        if self
            .ui
            .button(cx, ids!(ontology_show_inventory))
            .clicked(actions)
        {
            self.show_ontology_kind_in_inventory(cx);
            return true;
        }
        for (button, class) in [
            (ids!(ontology_show_metadata), RecordClass::Excluded),
            (ids!(ontology_show_unknown), RecordClass::Unknown),
        ] {
            if self.ui.button(cx, button).clicked(actions)
                && let Some(present_kind) = self.ontology.selection.kind.clone()
            {
                self.open_inventory_filter(
                    cx,
                    Filter {
                        kind: Some(present_kind),
                        class,
                        ..Default::default()
                    },
                );
                return true;
            }
        }
        false
    }

    fn handle_ontology_relation_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        for (slot, (button, name)) in TOP_BUTTON.iter().zip(TOP_NAME).enumerate() {
            if self.ui.button(cx, button).clicked(actions)
                || self.ui.button(cx, name).clicked(actions)
            {
                self.select_relation(
                    cx,
                    self.ontology
                        .relation_page
                        .saturating_mul(RELATION_ROWS)
                        .saturating_add(slot),
                );
                return;
            }
        }
        for (slot, (button, name)) in REL_BUTTON.iter().zip(REL_NAME).enumerate() {
            if self.ui.button(cx, button).clicked(actions)
                || self.ui.button(cx, name).clicked(actions)
            {
                self.select_kind_relation(cx, slot);
                return;
            }
        }
        let selected = [
            (&ROW_EXPLORE, &self.ontology.targets),
            (&ROW_DESTINATION, &self.ontology.destinations),
        ]
        .into_iter()
        .find_map(|(ids, targets)| {
            let slot = ids
                .iter()
                .position(|id| self.ui.button(cx, id).clicked(actions))?;
            targets.get(slot).cloned()
        });
        if let Some(target) = selected {
            self.explore_row(cx, target);
        }
    }

    fn select_relation(&mut self, cx: &mut Cx, index: usize) {
        let Some(model) = self.ontology.model.as_ref() else {
            return;
        };
        let Some(relation) = model.relations.get(index) else {
            return;
        };
        let key = relation_key(relation);
        let anchor = self
            .kind_center()
            .filter(|node| node.kind == relation.from_kind || node.kind == relation.to_kind)
            .map_or_else(|| relation.from_kind.clone(), |node| node.kind.clone());
        self.enter_relation(cx);
        self.ontology.selection = Selection {
            kind: Some(anchor),
            relation: Some(key),
        };
        self.sync_ontology(cx);
    }

    fn enter_relation(&mut self, cx: &mut Cx) {
        if self.ontology.selection.relation.is_none() {
            self.ontology.return_selection = Some(ReturnPoint {
                selection: self.ontology.selection.clone(),
                page: self.ontology.resource_page,
                query: self.ontology.resource_query.clone(),
                panel: self.ontology.panel,
            });
        }
        self.clear_member_search(cx);
        self.reset_panel_scroll(cx);
    }

    fn linked_center(&self, kind: &str) -> Option<&str> {
        self.kind_center()
            .map(|node| node.kind.as_str())
            .filter(|center| *center != kind)
    }

    fn selected_schema_edge(&self, indices: &[usize]) -> Option<usize> {
        let model = self.ontology.model.as_ref()?;
        let selection = &self.ontology.selection;
        selection.relation.as_ref()?;
        indices.iter().position(|&index| {
            model
                .relations
                .get(index)
                .is_some_and(|edge| crate::ontology::ui::is_selected(edge, selection))
        })
    }

    fn panel_relations(&self, model: &OntologyModel, kind: &str) -> Vec<usize> {
        let mut related = relations_of(model, kind);
        if let Some(center) = self.linked_center(kind) {
            related.retain(|slot| relation_touches(model, *slot, center));
        }
        related
    }

    fn select_kind_relation(&mut self, cx: &mut Cx, slot: usize) {
        let Some(model) = self.ontology.model.as_ref() else {
            return;
        };
        let Some(kind) = self.ontology.selection.kind.clone() else {
            return;
        };
        let offset = self.ontology.relation_page.saturating_mul(RELATION_ROWS);
        let Some(&index) = self
            .panel_relations(model, &kind)
            .get(offset.saturating_add(slot))
        else {
            return;
        };
        let Some(relation) = model.relations.get(index) else {
            return;
        };
        let key = relation_key(relation);
        self.enter_relation(cx);
        self.ontology.selection.relation = Some(key);
        self.sync_ontology(cx);
    }

    pub(super) fn ontology_target(&self, cx: &mut Cx, abs: Vec2d) -> Option<String> {
        [
            (&ROW_EXPLORE, &self.ontology.targets),
            (&ROW_DESTINATION, &self.ontology.destinations),
        ]
        .into_iter()
        .find_map(|(ids, targets)| {
            ids.iter().zip(targets).find_map(|(id, row)| {
                let row_ref = row.as_ref()?;
                let button = self.ui.widget(cx, id);
                let area = button.area();
                (button.visible() && area.is_valid(cx) && area.clipped_rect(cx).contains(abs))
                    .then(|| row_ref.key.clone())
            })
        })
    }

    fn explore_row(&mut self, cx: &mut Cx, target: Option<Row>) {
        match (explore_decision(target.is_some()), target) {
            (ExploreDecision::Open, Some(row)) => {
                self.explore_target(cx, row);
            }
            _ => {
                self.ui
                    .label(cx, ids!(ontology_note))
                    .set_text(cx, NOT_LOADED_NOTE);
                self.ui
                    .widget(cx, ids!(ontology_note))
                    .set_visible(cx, true);
            }
        }
    }

    fn select_ontology_kind(&mut self, cx: &mut Cx, kind: Option<String>) {
        self.reset_panel_scroll(cx);
        self.ontology.return_selection = None;
        self.ontology.panel = KindPanel::Connections;
        self.clear_member_search(cx);
        self.ontology.relation_page = 0;
        self.ontology.selection = Selection {
            kind,
            relation: None,
        };
        self.sync_ontology(cx);
    }

    fn reset_ontology_filter(&mut self, cx: &mut Cx) {
        self.clear_kind_search(cx);
        self.reset_panel_scroll(cx);
        self.ontology.return_selection = None;
        self.ontology.selection = Selection::default();
        self.ontology.panel = KindPanel::Connections;
        self.clear_member_search(cx);
        self.ontology.relation_page = 0;
    }

    pub(super) fn sync_restored_schema(&mut self, cx: &mut Cx) {
        self.ontology.prune_selection();
        if self.ontology.find_query.is_empty() {
            self.ontology.find_matches.clear();
            self.set_find_count(cx, "");
        } else {
            self.refresh_kind_matches(cx);
        }
        self.sync_ontology(cx);
    }

    fn refresh_kind_matches(&mut self, cx: &mut Cx) {
        let query = self.ontology.find_query.trim();
        if query.is_empty() {
            return;
        }
        let current = self.ontology.find_matches.get(self.ontology.find_cursor);
        let matches = self
            .ontology
            .model
            .as_ref()
            .map(|model| find_kinds(model, query))
            .unwrap_or_default();
        let index = current
            .and_then(|name| matches.iter().position(|kind| kind == name))
            .unwrap_or_default();
        let hint = if matches.is_empty() {
            "No kind matches".to_owned()
        } else {
            format!("{} of {}", index.saturating_add(1), matches.len())
        };
        self.ontology.find_matches = matches;
        self.ontology.find_cursor = index;
        self.set_find_count(cx, &hint);
    }

    fn clear_kind_search(&mut self, cx: &mut Cx) {
        if !self.ontology.find_query.is_empty() {
            self.ontology.find_query.clear();
            self.ontology.find_matches.clear();
            self.ontology.find_cursor = 0;
            self.ui.text_input(cx, ids!(ontology_find)).set_text(cx, "");
            self.set_find_count(cx, "");
        }
    }

    fn find_ontology_kind(&mut self, cx: &mut Cx, query: &str) {
        self.ontology.find_query = query.to_owned();
        let matches = match self.ontology.model.as_ref() {
            Some(model) => find_kinds(model, query),
            None => Vec::new(),
        };
        let text = if query.trim().is_empty() {
            String::new()
        } else if matches.is_empty() {
            String::from("No kind matches")
        } else {
            format!("1 of {}", matches.len())
        };
        let first = matches.first().cloned();
        self.ontology.find_matches = matches;
        self.ontology.find_cursor = 0;
        self.set_find_count(cx, &text);
        match first {
            Some(kind) => {
                self.focus_ontology_kind(cx, &kind);
                self.select_ontology_kind(cx, Some(kind));
            }
            None => self.sync_ontology(cx),
        }
    }

    fn cycle_ontology_match(&mut self, cx: &mut Cx) {
        let total = self.ontology.find_matches.len();
        if total == 0 {
            return;
        }
        self.ontology.find_cursor = self
            .ontology
            .find_cursor
            .saturating_add(1)
            .checked_rem(total)
            .unwrap_or(0);
        let cursor = self.ontology.find_cursor;
        let text = format!("{} of {total}", cursor.saturating_add(1));
        self.set_find_count(cx, &text);
        let kind = self.ontology.find_matches.get(cursor).cloned();
        if let Some(present_kind) = kind {
            self.focus_ontology_kind(cx, &present_kind);
            self.select_ontology_kind(cx, Some(present_kind));
        }
    }

    fn set_find_count(&mut self, cx: &mut Cx, text: &str) {
        self.ui
            .widget(cx, ids!(ontology_find_count))
            .set_visible(cx, !text.is_empty());
        self.ui
            .label(cx, ids!(ontology_find_count))
            .set_text(cx, text);
    }

    fn focus_ontology_kind(&mut self, cx: &mut Cx, kind: &str) {
        if !self.tag_mode && crate::data::deployed_only() {
            self.ontology.view = KindView::Around(kind.to_owned());
            return;
        }
        if let Some(mut dag) = self
            .ui
            .widget(cx, ids!(ontology_canvas))
            .borrow_mut::<DagView>()
        {
            dag.clear_focus(cx);
            dag.focus_id(cx, kind);
        }
    }

    fn show_ontology_kind_in_inventory(&mut self, cx: &mut Cx) {
        let Some(kind) = self.ontology.selection.kind.clone() else {
            return;
        };
        if self.tag_mode
            && let Some(model) = self.ontology.model.as_ref()
            && let Some(relation) = selected_relation(model, &self.ontology.selection)
            && let Some(tag) = super::tag_schema::filter(&relation.to_kind)
        {
            let kind_copy = Some(relation.from_kind.clone());
            let class = self.filter(cx).class;
            self.open_inventory_filter(
                cx,
                Filter {
                    class,
                    kind: kind_copy,
                    tag: Some(tag),
                    ..Default::default()
                },
            );
            return;
        }
        self.open_ontology_kind(cx, kind);
    }

    pub(super) fn open_ontology_kind(&mut self, cx: &mut Cx, kind: String) {
        if kind == ACCOUNT_SCOPE {
            self.open_account_scope(cx);
            return;
        }
        if let Some(tag) = super::tag_schema::filter(&kind) {
            self.open_tag(cx, tag);
            return;
        }
        let Some(node) = self
            .ontology
            .model
            .as_ref()
            .and_then(|model| model.kinds.iter().find(|node| node.kind == kind))
        else {
            return;
        };
        let details = self
            .ontology
            .details
            .get(&kind)
            .copied()
            .unwrap_or_default();
        let Some(mut class) = details.inventory_class(node.resources) else {
            self.select_ontology_kind(cx, Some(kind));
            return;
        };
        if class == RecordClass::Deployed && self.filter(cx).class == RecordClass::WithoutBenchmarks
        {
            class = RecordClass::WithoutBenchmarks;
        }
        let mut filter = Filter {
            class,
            kind: Some(kind),
            ..Default::default()
        };
        if self.tag_mode {
            filter.query = format!("tag:{}", self.tag_query.trim());
        }
        self.open_inventory_filter(cx, filter);
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    #[test]
    fn long_endpoint_names_keep_the_distinguishing_suffix() {
        let row = Row {
            name: "awsi-bench-12345678901234567890-lambda-00017".into(),
            region: "us-east-1".into(),
            ..Row::default()
        };
        let shown = compact_resource_name(&row);
        assert!(shown.starts_with("awsi-bench-"));
        assert!(shown.ends_with("lambda-00017"));
        assert!(shown.chars().count() < 36);
        let unicode = Row {
            name: "应用".repeat(40),
            ..row
        };
        assert!(compact_resource_name(&unicode).ends_with("应用"));
    }

    #[test]
    fn policy_example_names_show_the_readable_tail_and_location_once() {
        let id = "arn:aws:iam::123456789012:policy/example/provisioner-load-balancing";
        let row = Row {
            id: id.into(),
            name: id.into(),
            region: "global".into(),
            ..Row::default()
        };
        assert_eq!(
            ontology_resource_label(&row),
            "provisioner-load-balancing · global"
        );
    }
}
