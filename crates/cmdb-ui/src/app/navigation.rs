use super::{App, ChangedWithin, Filter, ResourceTable, ViewMode};
use crate::dag::estate::EstateMap;
use crate::ontology::ui::{KindPanel, ReturnPoint, Selection};
use inventory_relationships::neighborhood::View;
use makepad_widgets::{ButtonWidgetRefExt, Cx, LiveId, TextInputWidgetRefExt, ids};
use std::collections::VecDeque;

#[cfg(test)]
#[path = "navigation_handtest.rs"]
mod handtest;

const LIMIT: usize = 64;

#[derive(Default)]
pub(super) struct History {
    entries: VecDeque<Location>,
    pub(super) pending: Option<String>,
}

#[derive(PartialEq, Eq)]
struct Location {
    mode: ViewMode,
    filter: Filter,
    window: ChangedWithin,
    selected: Option<String>,
    tags: Option<String>,
    bookmark: Option<crate::workflows::Bookmark>,
    estate: Option<(Option<String>, usize)>,
    ontology: Option<Box<SchemaLocation>>,
}

#[derive(PartialEq, Eq)]
struct SchemaLocation {
    view: View,
    selection: Selection,
    previous: Option<ReturnPoint>,
    panel: KindPanel,
    relation_page: usize,
    resource_page: usize,
    query: String,
    find: String,
    cursor: usize,
}

impl History {
    fn push(&mut self, location: Location) {
        if self.entries.back() == Some(&location) {
            return;
        }
        if self.entries.len() >= LIMIT {
            self.entries.pop_front();
        }
        self.entries.push_back(location);
    }
}

impl App {
    pub(super) fn remember_location(&mut self, cx: &mut Cx) {
        let widget = self.table(cx);
        let Some(table) = widget.borrow::<ResourceTable>() else {
            return;
        };
        let estate = if self.view_mode == ViewMode::Estate {
            self.ui
                .widget(cx, ids!(estate_canvas))
                .borrow::<EstateMap>()
                .map(|map| (map.scope().map(str::to_owned), map.chip_page()))
        } else {
            None
        };
        let ontology = (self.view_mode == ViewMode::Ontology).then(|| {
            Box::new(SchemaLocation {
                view: self.ontology.view.clone(),
                selection: self.ontology.selection.clone(),
                previous: self.ontology.return_selection.clone(),
                panel: self.ontology.panel,
                relation_page: self.ontology.relation_page,
                resource_page: self.ontology.resource_page,
                query: self.ontology.resource_query.clone(),
                find: self.ontology.find_query.clone(),
                cursor: self.ontology.find_cursor,
            })
        });
        self.navigation.push(Location {
            estate,
            ontology,
            mode: self.view_mode,
            filter: table.filter(),
            window: table.changed_within(),
            selected: self
                .navigation
                .pending
                .clone()
                .or_else(|| table.selected_key()),
            tags: self.tag_mode.then(|| self.tag_query.clone()),
            bookmark: self.investigation_override.clone(),
        });
        self.navigation.pending = None;
        self.sync_back(cx);
    }

    pub(super) fn sync_back(&self, cx: &mut Cx) {
        let enabled = !self.navigation.entries.is_empty()
            || (self.view_mode == ViewMode::Graph
                && self.topology_graph().is_none()
                && !self.map_history.is_empty())
            || (self.view_mode == ViewMode::Ontology && self.ontology.selection.relation.is_some());
        self.ui
            .button(cx, ids!(workspace_back))
            .set_enabled(cx, enabled);
    }

    pub(super) fn graph_back(&mut self, cx: &mut Cx) -> bool {
        let Some(previous) = self.back_target() else {
            return false;
        };
        if !self
            .selected_row(cx)
            .is_some_and(|row| row.key == previous.key)
            && !self.request_selection(cx, previous.clone())
        {
            self.map_history.push_back(previous);
        }
        self.sync_view(cx);
        self.explore_centre_selected(cx);
        true
    }

    pub(super) fn navigate_back(&mut self, cx: &mut Cx) {
        if self.view_mode == ViewMode::Ontology && self.ontology.selection.relation.is_some() {
            self.back_from_relation(cx);
            return;
        }
        if self.view_mode == ViewMode::Graph
            && self.topology_graph().is_none()
            && self.graph_back(cx)
        {
            return;
        }
        let Some(location) = self.navigation.entries.pop_back() else {
            self.sync_back(cx);
            return;
        };
        let reload = self.filter(cx) != location.filter;
        if reload && !self.request_filter(cx, location.filter.clone()) {
            self.navigation.entries.push_back(location);
            return;
        }
        self.sync_filter_inputs(cx, &location.filter);
        self.tag_mode = location.tags.is_some();
        self.tag_query = location.tags.unwrap_or_default();
        for id in [ids!(estate_tag_search), ids!(ontology_tag_search)] {
            self.ui.text_input(cx, id).set_text(cx, &self.tag_query);
        }
        self.set_changed_within(cx, location.window);
        self.investigation_override = location.bookmark;
        let same_mode = self.view_mode == location.mode;
        self.show_mode(cx, location.mode);
        if let Some((scope, page)) = location.estate {
            self.sync_estate_map(cx);
            if let Some(mut map) = self
                .ui
                .widget(cx, ids!(estate_canvas))
                .borrow_mut::<EstateMap>()
            {
                map.set_scope(cx, scope.as_deref());
                map.set_chip_page(page);
            }
        }
        if let Some(schema) = location.ontology {
            if same_mode
                && self.ontology.tag_filter != self.tag_mode.then(|| self.tag_query.clone())
            {
                self.start_ontology_pass(cx);
            }
            self.restore_schema(cx, *schema);
        }
        self.navigation.pending = location.selected;
        if !reload
            && self
                .table(cx)
                .borrow::<ResourceTable>()
                .is_some_and(|t| t.can_drill())
        {
            self.restore_location_selection(cx, true);
        }
        self.refresh(cx);
    }

    fn restore_schema(&mut self, cx: &mut Cx, saved: SchemaLocation) {
        self.ontology.view = saved.view;
        self.ontology.selection = saved.selection;
        self.ontology.return_selection = saved.previous;
        self.ontology.panel = saved.panel;
        self.ontology.relation_page = saved.relation_page;
        self.ontology.resource_page = saved.resource_page;
        self.ontology.resource_query = saved.query;
        self.ontology.find_query = saved.find;
        self.ontology.find_cursor = saved.cursor;
        self.ui
            .text_input(cx, ids!(ontology_member_search))
            .set_text(cx, &self.ontology.resource_query);
        self.ui
            .text_input(cx, ids!(ontology_find))
            .set_text(cx, &self.ontology.find_query);
        self.sync_restored_schema(cx);
    }

    pub(super) fn restore_location_selection(&mut self, cx: &mut Cx, finished: bool) {
        let Some(key) = self.navigation.pending.take() else {
            return;
        };
        let widget = self.table(cx);
        let Some(mut table) = widget.borrow_mut::<ResourceTable>() else {
            return;
        };
        let position = table.display_position(&key);
        let row = if position.is_some() {
            table.row_for_id(&key)
        } else if matches!(
            self.view_mode,
            ViewMode::Graph | ViewMode::Estate | ViewMode::Investigation
        ) {
            table
                .estate()
                .nodes
                .iter()
                .find(|row| row.key == key)
                .cloned()
        } else {
            None
        };
        let Some(present_row) = row else {
            if !finished {
                self.navigation.pending = Some(key);
            }
            return;
        };
        if let Some(index) = position {
            table.record_selected_visible_index(index);
            if self.view_mode == ViewMode::Table {
                table.scroll_selection_into_view(cx, index, true);
            }
        }
        let changed = table.selected_key().as_deref() != Some(&key);
        drop(table);
        if changed {
            self.request_selection(cx, present_row);
        }
        if self.view_mode == ViewMode::Graph
            && self.topology_graph().is_none()
            && !self.explore_rows.contains_key(&key)
        {
            self.explore_seed_selected(cx);
        }
    }
}
