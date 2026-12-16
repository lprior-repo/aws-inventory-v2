//! The Ontology tab's glue: starts the schema read, applies its result, and
//! routes the map and panel controls. The presentation lives in `crate::ontology`.

use super::*;
use crate::dag::widget::{DagSelectAction, DagView};
use crate::data::Row;
use crate::ontology::model::{OntologyModel, RelationSample};
use crate::ontology::ui::{
    PANEL_ROWS, find_kinds, kind_title, pair_lines, relation_choice, relation_sources,
    relation_title, relations_of, sample_for, schema_graph, status_text,
};
use std::collections::BTreeMap;

const ROW_TEXT: [&[LiveId]; PANEL_ROWS] = [
    ids!(ontology_text_0),
    ids!(ontology_text_1),
    ids!(ontology_text_2),
    ids!(ontology_text_3),
    ids!(ontology_text_4),
    ids!(ontology_text_5),
    ids!(ontology_text_6),
    ids!(ontology_text_7),
    ids!(ontology_text_8),
    ids!(ontology_text_9),
];

const ROW_EXPLORE: [&[LiveId]; PANEL_ROWS] = [
    ids!(ontology_explore_0),
    ids!(ontology_explore_1),
    ids!(ontology_explore_2),
    ids!(ontology_explore_3),
    ids!(ontology_explore_4),
    ids!(ontology_explore_5),
    ids!(ontology_explore_6),
    ids!(ontology_explore_7),
    ids!(ontology_explore_8),
    ids!(ontology_explore_9),
];

const ROW_BOX: [&[LiveId]; PANEL_ROWS] = [
    ids!(ontology_row_0),
    ids!(ontology_row_1),
    ids!(ontology_row_2),
    ids!(ontology_row_3),
    ids!(ontology_row_4),
    ids!(ontology_row_5),
    ids!(ontology_row_6),
    ids!(ontology_row_7),
    ids!(ontology_row_8),
    ids!(ontology_row_9),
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

    /// Refresh starts a new read only once the tab has been opened.
    pub(super) fn refresh_ontology(&mut self, cx: &mut Cx) {
        if self.ontology.requested {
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
            }
        }
        self.ontology.prune_selection();
        self.sync_ontology(cx);
    }

    pub(super) fn sync_ontology(&mut self, cx: &mut Cx) {
        let status = match (
            &self.ontology.error,
            self.ontology.loading,
            &self.ontology.model,
        ) {
            (Some(error), _, _) => error.clone(),
            (None, true, _) => String::from("Reading relationships…"),
            (None, false, Some(model)) => status_text(model),
            (None, false, None) => String::new(),
        };
        self.ui
            .label(cx, ids!(ontology_status))
            .set_text(cx, &status);
        let graph = self
            .ontology
            .model
            .as_ref()
            .map(schema_graph)
            .unwrap_or_default();
        let selected = self.ontology.selection.kind.clone();
        let canvas = self.ui.widget(cx, ids!(ontology_canvas));
        if let Some(mut dag) = canvas.borrow_mut::<DagView>() {
            dag.set_dag(cx, graph);
            match selected {
                Some(kind) => {
                    if !dag.select_id(cx, &kind) {
                        dag.clear_selection(cx);
                    }
                }
                None => dag.clear_selection(cx),
            }
        }
        self.sync_ontology_panel(cx);
    }

    /// Fills the side panel for the selected kind, or for one of its relations.
    fn sync_ontology_panel(&mut self, cx: &mut Cx) {
        let Some(model) = self.ontology.model.clone() else {
            self.ui
                .label(cx, ids!(ontology_kind_title))
                .set_text(cx, "");
            self.ui
                .label(cx, ids!(ontology_relation_title))
                .set_text(cx, "");
            self.set_ontology_rows(cx, &[]);
            return;
        };
        let Some(kind) = self.ontology.selection.kind.clone() else {
            self.ui
                .label(cx, ids!(ontology_kind_title))
                .set_text(cx, "Select a kind on the map");
            self.ui
                .label(cx, ids!(ontology_relation_title))
                .set_text(cx, "");
            self.set_ontology_rows(cx, &[]);
            return;
        };
        let node = model.kinds.iter().find(|node| node.kind == kind);
        let title = node.map_or_else(|| kind.clone(), kind_title);
        self.ui
            .label(cx, ids!(ontology_kind_title))
            .set_text(cx, &title);
        match self
            .ontology
            .selection
            .relation
            .and_then(|index| model.relations.get(index))
        {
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
                self.set_ontology_rows(cx, &lines);
            }
            None => {
                let mut text = String::new();
                for index in relations_of(&model, &kind) {
                    if let Some(relation) = model.relations.get(index) {
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        text.push_str(&relation_choice(relation, &kind));
                    }
                }
                self.ui
                    .label(cx, ids!(ontology_relation_title))
                    .set_text(cx, &text);
                let resources = self.ontology_resources(cx, &kind);
                self.set_ontology_rows(cx, &resources);
            }
        }
    }

    /// The first loaded resources of a kind, as `name · id` lines.
    fn ontology_resources(&self, cx: &mut Cx, kind: &str) -> Vec<String> {
        let table = self.table(cx);
        let Some(table) = table.borrow::<ResourceTable>() else {
            return Vec::new();
        };
        table
            .estate()
            .nodes
            .iter()
            .filter(|row: &&Row| row.kind == kind)
            .take(PANEL_ROWS)
            .map(|row| format!("{} · {}", row.name, row.id))
            .collect()
    }

    /// Shows `lines` in the first rows, each with an Explore button; hides the rest.
    fn set_ontology_rows(&mut self, cx: &mut Cx, lines: &[String]) {
        let rows = ROW_BOX.iter().zip(ROW_TEXT.iter()).zip(ROW_EXPLORE.iter());
        for (index, ((boxed, text), explore)) in rows.enumerate() {
            let line = lines.get(index);
            self.ui.widget(cx, boxed).set_visible(cx, line.is_some());
            if let Some(line) = line {
                self.ui.label(cx, text).set_text(cx, line);
            }
            self.ui.widget(cx, explore).set_visible(cx, line.is_some());
        }
        let has_kind = self.ontology.selection.kind.is_some();
        self.ui
            .widget(cx, ids!(ontology_show_inventory))
            .set_visible(cx, has_kind);
        self.ui
            .widget(cx, ids!(ontology_relation_next))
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
        let uid = self.ui.widget(cx, ids!(ontology_canvas)).widget_uid();
        if let Some(action) = actions.find_widget_action(uid) {
            let id = action.cast::<DagSelectAction>().id;
            self.select_ontology_kind(cx, id);
        }
        if self
            .ui
            .button(cx, ids!(ontology_show_inventory))
            .clicked(actions)
        {
            self.show_ontology_kind_in_inventory(cx);
        }
        if self
            .ui
            .button(cx, ids!(ontology_relation_next))
            .clicked(actions)
        {
            self.cycle_ontology_relation(cx);
        }
        for explore in ROW_EXPLORE {
            if self.ui.button(cx, explore).clicked(actions) {
                self.open_relationships(cx);
                break;
            }
        }
    }

    fn select_ontology_kind(&mut self, cx: &mut Cx, kind: Option<String>) {
        self.ontology.selection = crate::ontology::ui::Selection {
            kind,
            relation: None,
        };
        self.sync_ontology(cx);
    }

    /// Focuses and selects the first kind whose name matches `query`.
    fn find_ontology_kind(&mut self, cx: &mut Cx, query: &str) {
        let Some(model) = self.ontology.model.as_ref() else {
            return;
        };
        let first = find_kinds(model, query).into_iter().next();
        if let Some(mut dag) = self
            .ui
            .widget(cx, ids!(ontology_canvas))
            .borrow_mut::<DagView>()
        {
            dag.clear_focus(cx);
            if let Some(kind) = &first {
                dag.focus_id(cx, kind);
            }
        }
        if first.is_some() {
            self.select_ontology_kind(cx, first);
        }
    }

    /// Moves through the kind's relations, then back to the kind alone.
    fn cycle_ontology_relation(&mut self, cx: &mut Cx) {
        let Some(model) = self.ontology.model.as_ref() else {
            return;
        };
        let Some(kind) = self.ontology.selection.kind.clone() else {
            return;
        };
        let related = relations_of(model, &kind);
        let next = match self.ontology.selection.relation {
            None => related.first().copied(),
            Some(current) => related
                .iter()
                .position(|&index| index == current)
                .and_then(|position| related.get(position.saturating_add(1)))
                .copied(),
        };
        self.ontology.selection.relation = next;
        self.sync_ontology(cx);
    }

    fn show_ontology_kind_in_inventory(&mut self, cx: &mut Cx) {
        let Some(kind) = self.ontology.selection.kind.clone() else {
            return;
        };
        let mut filter = self.filter(cx);
        filter.kind = Some(kind);
        self.request_filter(cx, filter);
        self.set_view_mode(cx, ViewMode::Table);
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
