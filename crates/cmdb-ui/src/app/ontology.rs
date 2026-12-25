//! The Ontology tab's glue: starts the schema read, applies its result, and
//! routes the map and panel controls. The presentation lives in `crate::ontology`.

use super::*;
use crate::dag::graph::DagGraph;
use crate::dag::widget::{DagEdgeAction, DagSelectAction, DagView};
use crate::data::Row;
use crate::ontology::model::{OntologyModel, RelationSample};
use crate::ontology::ui::{
    ExploreDecision, NOT_LOADED_NOTE, PANEL_ROWS, RELATION_ROWS, Selection, count, ellipsize,
    explore_decision, find_kinds, friendly_kind, is_selected, kind_title, list_note, pair_lines,
    relation_choice, relation_key, relation_sources, relation_title, relations_of, sample_for,
    schema_graph, selected_relation, status_text,
};
use crate::table::badge_colour;
use std::collections::BTreeMap;

/// A fixed list of widget paths, for indexing the panel rows in order.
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

/// Characters a top-list line may show before it is cut with an ellipsis.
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

impl App {
    /// Starts one schema read on the worker, passing the resources per kind the table holds.
    pub(super) fn start_ontology_pass(&mut self, cx: &mut Cx) {
        let counts = self.ontology_kind_counts(cx);
        self.ontology.requested = true;
        self.ontology.loading = true;
        self.ontology.error = None;
        let started = match self.worker.as_ref() {
            Some(worker) => worker.ontology(counts),
            None => Err(String::from("The database is not connected yet")),
        };
        if let Err(error) = started {
            self.ontology.loading = false;
            self.ontology.error = Some(format!("Couldn't read relationships · {error}"));
        }
        self.sync_ontology(cx);
    }

    /// Opening the tab starts the read once; later opens show what is loaded.
    pub(super) fn activate_ontology(&mut self, cx: &mut Cx) {
        if self.ontology.requested {
            self.sync_ontology(cx);
        } else {
            self.start_ontology_pass(cx);
        }
    }

    /// Refresh starts a new read only once the tab has been opened. The read waits for
    /// the refreshed estate to finish loading, see `start_pending_ontology`.
    pub(super) fn refresh_ontology(&mut self, _cx: &mut Cx) {
        if self.ontology.requested {
            self.ontology.refresh_pending = true;
        }
    }

    /// Starts a refresh read once the estate has loaded in full, so the counts it passes
    /// are those of the estate it reads.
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
            Some(error) => self.ontology.error = Some(error),
            None => {
                self.ontology.error = None;
                self.ontology.model = Some(model);
                self.ontology.samples = samples;
                // A find typed while the model was loading matched nothing; match it now.
                let query = self.ontology.find_query.clone();
                if !query.trim().is_empty() {
                    self.find_ontology_kind(cx, &query);
                }
            }
        }
        self.ontology.prune_selection();
        self.sync_ontology(cx);
    }

    pub(super) fn sync_ontology(&mut self, cx: &mut Cx) {
        let schema = self
            .ontology
            .model
            .as_ref()
            .map(schema_graph)
            .unwrap_or_default();
        let status = match (
            &self.ontology.error,
            self.ontology.loading,
            &self.ontology.model,
        ) {
            (Some(error), _, _) => error.clone(),
            (None, true, _) => String::from("Reading relationships…"),
            (None, false, Some(model)) => {
                let mut text = status_text(model);
                if schema.undrawn_relations > 0 {
                    text.push_str(&format!(
                        " · {} relationship types not drawn",
                        count(schema.undrawn_relations)
                    ));
                }
                text
            }
            (None, false, None) => String::new(),
        };
        self.ui
            .label(cx, ids!(ontology_status))
            .set_text(cx, &status);
        let graph = schema.graph;
        let selected = self.ontology.selection.kind.clone();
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
                .is_some_and(|kind| dag.select_id(cx, kind));
            if !kept {
                dag.clear_selection(cx);
            }
            dag.set_highlight_pair(cx, pair);
            dag.set_marked(cx, &marks);
        }
        self.sync_ontology_panel(cx);
    }

    /// The `(from, to)` node pair of the selected relation, as the canvas indexes it.
    fn ontology_highlight_pair(&self, graph: &DagGraph) -> Option<(usize, usize)> {
        let model = self.ontology.model.as_ref()?;
        let relation = selected_relation(model, &self.ontology.selection)?;
        let from = graph.index_of(&relation.from_kind)?;
        let to = graph.index_of(&relation.to_kind)?;
        Some((from, to))
    }

    /// Fills the side panel: the estate summary with nothing selected; with a
    /// kind selected, its relations and resources; with a relation selected, its pairs.
    fn sync_ontology_panel(&mut self, cx: &mut Cx) {
        self.ui
            .widget(cx, ids!(ontology_note))
            .set_visible(cx, false);
        self.set_list_note(cx, None);
        let Some(model) = self.ontology.model.clone() else {
            self.set_ontology_summary(cx, None);
            self.set_ontology_relations(cx, None, &[]);
            self.set_ontology_rows(cx, &[], Vec::new());
            return;
        };
        let Some(kind) = self.ontology.selection.kind.clone() else {
            self.ui
                .label(cx, ids!(ontology_kind_title))
                .set_text(cx, "How this estate wires up");
            self.ui.label(cx, ids!(ontology_relation_title)).set_text(
                cx,
                "The largest relationship types. Click one to see its pairs.",
            );
            self.ui
                .widget(cx, ids!(ontology_swatch))
                .set_visible(cx, false);
            self.ui
                .widget(cx, ids!(ontology_show_inventory))
                .set_visible(cx, false);
            self.set_ontology_summary(cx, Some(&model));
            self.set_ontology_relations(cx, None, &[]);
            self.set_ontology_rows(cx, &[], Vec::new());
            return;
        };
        self.set_ontology_summary(cx, None);
        let node = model.kinds.iter().find(|node| node.kind == kind);
        let title = node.map_or_else(|| kind.clone(), kind_title);
        self.ui
            .label(cx, ids!(ontology_kind_title))
            .set_text(cx, &title);
        let colour = badge_colour(&kind);
        self.ui
            .widget(cx, ids!(ontology_swatch))
            .set_visible(cx, true);
        let mut swatch = self.ui.view(cx, ids!(ontology_swatch));
        script_apply_eval!(cx, swatch, {draw_bg +: {color: #(colour)}});
        swatch.redraw(cx);
        self.ui
            .widget(cx, ids!(ontology_show_inventory))
            .set_visible(cx, true);
        let related: Vec<usize> = relations_of(&model, &kind)
            .into_iter()
            .take(RELATION_ROWS)
            .collect();
        self.set_ontology_relations(cx, Some((&model, &kind)), &related);
        match selected_relation(&model, &self.ontology.selection) {
            Some(relation) => {
                let mut text = relation_title(relation);
                for line in relation_sources(relation) {
                    text.push('\n');
                    text.push_str(&line);
                }
                self.ui
                    .label(cx, ids!(ontology_relation_title))
                    .set_text(cx, &text);
                let sample = sample_for(&self.ontology.samples, relation);
                let lines = pair_lines(sample);
                let note = list_note(lines.len(), relation.count, "pairs");
                let targets = self.ontology_pair_targets(cx, sample);
                self.set_ontology_rows(cx, &lines, targets);
                self.set_list_note(cx, note);
            }
            None => {
                self.ui
                    .label(cx, ids!(ontology_relation_title))
                    .set_text(cx, "Click a relation to see the real pairs behind it.");
                let (resources, total) = self.ontology_resources(cx, &kind);
                let lines: Vec<String> = resources
                    .iter()
                    .map(|row| format!("{} · {}", row.name, row.id))
                    .collect();
                let note = list_note(lines.len(), total, "resources");
                self.set_ontology_rows(cx, &lines, resources.into_iter().map(Some).collect());
                self.set_list_note(cx, note);
            }
        }
    }

    /// The top relation types of the estate, shown while no kind is selected.
    fn set_ontology_summary(&mut self, cx: &mut Cx, model: Option<&OntologyModel>) {
        let visible = model.is_some() && self.ontology.selection.kind.is_none();
        self.ui
            .widget(cx, ids!(ontology_top))
            .set_visible(cx, visible);
        for (slot, (((row, button), name), count_label)) in TOP_ROW
            .iter()
            .zip(TOP_BUTTON.iter())
            .zip(TOP_NAME.iter())
            .zip(TOP_COUNT.iter())
            .enumerate()
        {
            let relation = if visible {
                model.and_then(|model| model.relations.get(slot))
            } else {
                None
            };
            self.ui.widget(cx, row).set_visible(cx, relation.is_some());
            if let Some(relation) = relation {
                let line = format!(
                    "{} → {}",
                    friendly_kind(&relation.from_kind),
                    friendly_kind(&relation.to_kind)
                );
                self.ui
                    .button(cx, button)
                    .set_text(cx, &ellipsize(&line, TOP_LINE_CHARS));
                self.ui.label(cx, name).set_text(cx, &relation.relation);
                self.ui
                    .label(cx, count_label)
                    .set_text(cx, &count(relation.count));
            }
        }
        let total = model.map_or(0, |model| model.relations.len());
        let shown = total.min(RELATION_ROWS);
        let note = if visible {
            list_note(shown, total, "relationship types")
        } else {
            None
        };
        self.set_note_label(cx, ids!(ontology_top_note), note);
    }

    /// The relation rows of the selected kind: the pill, the other kind, and the count.
    /// `context` is the model and kind; `shown` are indices into `model.relations`.
    fn set_ontology_relations(
        &mut self,
        cx: &mut Cx,
        context: Option<(&OntologyModel, &str)>,
        shown: &[usize],
    ) {
        let visible = context.is_some();
        self.ui
            .widget(cx, ids!(ontology_relations))
            .set_visible(cx, visible);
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
            let selected =
                relation.is_some_and(|relation| is_selected(relation, &self.ontology.selection));
            style_relation_row(cx, self.ui.button(cx, button), selected);
            if let (Some(relation), Some((_, kind))) = (relation, context) {
                self.ui.label(cx, name).set_text(cx, &relation.relation);
                self.ui
                    .button(cx, button)
                    .set_text(cx, &relation_choice(relation, kind));
                self.ui
                    .label(cx, count_label)
                    .set_text(cx, &count(relation.count));
            }
        }
        let note = context.and_then(|(model, kind)| {
            list_note(
                shown.len(),
                relations_of(model, kind).len(),
                "relationship types",
            )
        });
        self.set_note_label(cx, ids!(ontology_relations_note), note);
    }

    /// The loaded resources of a kind in table order, and how many the kind has in all.
    fn ontology_resources(&self, cx: &mut Cx, kind: &str) -> (Vec<Row>, usize) {
        let table = self.table(cx);
        let Some(table) = table.borrow::<ResourceTable>() else {
            return (Vec::new(), 0);
        };
        let matching: Vec<&Row> = table
            .estate()
            .nodes
            .iter()
            .filter(|row| row.kind == kind)
            .collect();
        let total = matching.len();
        let shown = matching.into_iter().take(PANEL_ROWS).cloned().collect();
        (shown, total)
    }

    /// Shows `note` under the pairs or resources list; hides the label when there is none.
    fn set_list_note(&mut self, cx: &mut Cx, note: Option<String>) {
        self.set_note_label(cx, ids!(ontology_list_note), note);
    }

    /// Sets a note label's text, and shows it only when there is a note.
    fn set_note_label(&mut self, cx: &mut Cx, id: &[LiveId], note: Option<String>) {
        self.ui
            .label(cx, id)
            .set_text(cx, note.as_deref().unwrap_or(""));
        self.ui.widget(cx, id).set_visible(cx, note.is_some());
    }

    /// Loaded rows for the endpoints of the shown pairs, so Explore can select them.
    fn ontology_pair_targets(
        &self,
        cx: &mut Cx,
        sample: Option<&RelationSample>,
    ) -> Vec<Option<Row>> {
        let table = self.table(cx);
        let Some(table) = table.borrow::<ResourceTable>() else {
            return Vec::new();
        };
        sample.map_or_else(Vec::new, |sample| {
            sample
                .pairs
                .iter()
                .take(PANEL_ROWS)
                .map(|(from, _)| table.row_for_node(from))
                .collect()
        })
    }

    /// Shows `lines` in the first rows, each with an Explore button; hides the rest.
    fn set_ontology_rows(&mut self, cx: &mut Cx, lines: &[String], targets: Vec<Option<Row>>) {
        let rows = ROW_BOX.iter().zip(ROW_TEXT.iter()).zip(ROW_EXPLORE.iter());
        for (index, ((boxed, text), explore)) in rows.enumerate() {
            let line = lines.get(index);
            self.ui.widget(cx, boxed).set_visible(cx, line.is_some());
            if let Some(line) = line {
                self.ui.label(cx, text).set_text(cx, line);
            }
            self.ui.widget(cx, explore).set_visible(cx, line.is_some());
        }
        self.ontology.targets = targets;
        let has_kind = self.ontology.selection.kind.is_some();
        self.ui
            .widget(cx, ids!(ontology_rows))
            .set_visible(cx, has_kind);
    }

    pub(super) fn handle_ontology_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(ontology_fit)).clicked(actions)
            && let Some(mut dag) = self
                .ui
                .widget(cx, ids!(ontology_canvas))
                .borrow_mut::<DagView>()
        {
            dag.fit_graph(cx);
        }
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
        let canvas = self.ui.widget(cx, ids!(ontology_canvas));
        let mut edge_slot = None;
        let mut kind = None;
        for item in canvas.filter_actions(actions) {
            if let Some(edge) = item.action.downcast_ref::<DagEdgeAction>()
                && let Some(slot) = edge.slot
            {
                edge_slot = Some(slot);
            }
            if let Some(select) = item.action.downcast_ref::<DagSelectAction>() {
                kind = Some(select.id.clone());
            }
        }
        // The canvas edge slot is not the relation index once a relation goes undrawn,
        // so the slot is mapped back through the same graph the canvas holds.
        if let Some(slot) = edge_slot {
            let index = self
                .ontology
                .model
                .as_ref()
                .and_then(|model| schema_graph(model).relation_of_edge.get(slot).copied());
            if let Some(index) = index {
                self.select_relation(cx, index);
            }
            return;
        }
        if let Some(id) = kind {
            self.select_ontology_kind(cx, id);
        }
        if self
            .ui
            .button(cx, ids!(ontology_show_inventory))
            .clicked(actions)
        {
            self.show_ontology_kind_in_inventory(cx);
        }
        for (slot, button) in TOP_BUTTON.iter().enumerate() {
            if self.ui.button(cx, button).clicked(actions) {
                self.select_relation(cx, slot);
                return;
            }
        }
        for (slot, button) in REL_BUTTON.iter().enumerate() {
            if self.ui.button(cx, button).clicked(actions) {
                self.select_kind_relation(cx, slot);
                return;
            }
        }
        for (slot, explore) in ROW_EXPLORE.iter().enumerate() {
            if self.ui.button(cx, explore).clicked(actions) {
                self.explore_row(cx, slot);
                return;
            }
        }
    }

    /// Selects relation `index` of the model, together with the kind it starts from.
    /// Used by the summary list and by a click on a schema edge.
    fn select_relation(&mut self, cx: &mut Cx, index: usize) {
        let Some(model) = self.ontology.model.as_ref() else {
            return;
        };
        let Some(relation) = model.relations.get(index) else {
            return;
        };
        self.ontology.selection = Selection {
            kind: Some(relation.from_kind.clone()),
            relation: Some(relation_key(relation)),
        };
        self.sync_ontology(cx);
    }

    /// Selects the `slot`th relation of the selected kind.
    fn select_kind_relation(&mut self, cx: &mut Cx, slot: usize) {
        let Some(model) = self.ontology.model.as_ref() else {
            return;
        };
        let Some(kind) = self.ontology.selection.kind.clone() else {
            return;
        };
        let Some(&index) = relations_of(model, &kind).get(slot) else {
            return;
        };
        let Some(relation) = model.relations.get(index) else {
            return;
        };
        self.ontology.selection.relation = Some(relation_key(relation));
        self.sync_ontology(cx);
    }

    /// Selects the resource on row `slot` in the table, then opens its Relationships.
    /// A row whose resource is not loaded opens nothing and says so in the panel.
    fn explore_row(&mut self, cx: &mut Cx, slot: usize) {
        let target = self.ontology.targets.get(slot).cloned().flatten();
        match (explore_decision(target.is_some()), target) {
            (ExploreDecision::Open, Some(row)) => {
                self.request_selection(cx, row);
                self.open_relationships(cx);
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
        self.ontology.selection = Selection {
            kind,
            relation: None,
        };
        self.sync_ontology(cx);
    }

    /// Marks every kind matching `query`, centres the first, and selects it.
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

    /// Enter moves to the next match, centres it and selects it.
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
        if let Some(kind) = kind {
            self.focus_ontology_kind(cx, &kind);
            self.select_ontology_kind(cx, Some(kind));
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

    /// Centres the canvas on one kind.
    fn focus_ontology_kind(&mut self, cx: &mut Cx, kind: &str) {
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
        let mut filter = self.filter(cx);
        filter.kind = Some(kind);
        self.open_inventory_filter(cx, filter);
    }

    /// Counts of loaded deployed resources per kind, in kind order.
    fn ontology_kind_counts(&self, cx: &mut Cx) -> Vec<(String, usize)> {
        let table = self.table(cx);
        let Some(table) = table.borrow::<ResourceTable>() else {
            return Vec::new();
        };
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for row in table.estate().nodes.iter() {
            let total = counts.entry(row.kind.clone()).or_insert(0);
            *total = total.saturating_add(1);
        }
        counts.into_iter().collect()
    }
}

/// Paints one relation row. The selected relation fills with the selection token and
/// dark text, so its label stays readable; the other rows take the ordinary tab face.
/// Called when the panel is filled or the selection changes, never on a draw.
fn style_relation_row(cx: &mut Cx, mut button: ButtonRef, selected: bool) {
    if selected {
        script_apply_eval!(cx, button, {
            draw_bg +: {
                color: mod.tokens.selection, color_hover: mod.tokens.selection,
                color_focus: mod.tokens.selection, color_down: mod.tokens.selection,
                border_color_hover: mod.tokens.selection, border_color_focus: mod.tokens.selection
            }
            draw_text +: {
                color: mod.tokens.bg, color_hover: mod.tokens.bg,
                color_focus: mod.tokens.bg, color_down: mod.tokens.bg
            }
        });
    } else {
        script_apply_eval!(cx, button, {
            draw_bg +: {
                color: mod.tokens.surface, color_hover: mod.tokens.surface_raised,
                color_focus: mod.tokens.surface, color_down: mod.tokens.surface_hover,
                border_color_hover: mod.tokens.border_strong, border_color_focus: mod.tokens.border
            }
            draw_text +: {
                color: mod.tokens.text_secondary, color_hover: mod.tokens.text_strong,
                color_focus: mod.tokens.text, color_down: mod.tokens.text_strong
            }
        });
    }
}
