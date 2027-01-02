use super::{App, DataWorker, Filter, ResourceTable, ViewMode};
use crate::chrome::FACET_CONTROLS;
use makepad_widgets::{Animate, CheckBoxWidgetRefExt, Cx, LiveId, TextInputWidgetRefExt, ids};

impl App {
    pub(super) fn request_page(&mut self, cx: &mut Cx) {
        let filter = self.filter(cx);
        self.request_filter(cx, filter);
    }

    pub(super) fn request_more(&mut self, cx: &mut Cx) {
        if self.shutting_down || self.frame_harness.is_some() {
            return;
        }
        let Some(filter) = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .and_then(|mut table| table.begin_more())
        else {
            return;
        };
        let result = self.load_more(&filter);
        if let Err(error) = result {
            self.apply_more_error(cx, &filter, error);
        }
    }

    fn load_more(&self, filter: &Filter) -> Result<(), String> {
        self.worker.as_ref().map_or_else(
            || Err("inventory worker is not running".to_owned()),
            |worker| worker.load_more(filter.clone()).map_err(String::from),
        )
    }

    fn apply_more_error(&mut self, cx: &mut Cx, filter: &Filter, error: String) {
        let accepted = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.apply_more(cx, filter, Vec::new(), false, Some(error)));
        if accepted {
            self.sync_inventory_panels(cx);
        }
    }

    pub(super) fn request_filter(&mut self, cx: &mut Cx, filter: Filter) -> bool {
        if self.shutting_down
            || (crate::data::deployed_only() && !filter.class.is_deployment_scope())
        {
            return false;
        }
        if self.retry_worker || self.worker.as_ref().is_none_or(DataWorker::is_closed) {
            self.start_worker(cx);
        }
        let result = self.dispatch_filter(&filter);
        if result.is_err() {
            self.retry_worker = self.worker.as_ref().is_none_or(DataWorker::is_closed);
        }
        let previous = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .map(|table| table.filter());
        let accepted = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.apply_filter_result(cx, filter.clone(), result));
        if !accepted {
            let accepted_filter = self.filter(cx);
            self.sync_filter_inputs(cx, &accepted_filter);
            self.sync_inventory_panels(cx);
            self.refresh(cx);
            return false;
        }
        self.finish_accepted_filter(cx, previous.as_ref(), &filter);
        self.sync_inventory_panels(cx);
        self.refresh(cx);
        true
    }

    fn dispatch_filter(&self, filter: &Filter) -> Result<(), String> {
        self.worker.as_ref().map_or_else(
            || Err("inventory worker is not running".to_owned()),
            |worker| {
                if crate::data::deployed_only() && !self.estate_reload_pending {
                    worker.filter_rows(filter.clone()).map_err(String::from)
                } else {
                    worker.refresh(filter.clone()).map_err(String::from)
                }
            },
        )
    }

    fn finish_accepted_filter(&mut self, cx: &mut Cx, previous: Option<&Filter>, filter: &Filter) {
        self.navigation.pending = None;
        self.map_history.clear();
        if crate::data::deployed_only() {
            self.sync_deployed_scope(cx, previous, filter);
        }
        let current = self
            .table(cx)
            .borrow::<ResourceTable>()
            .map(|table| table.filter());
        if let Some(present_current) = current
            && Self::clears_investigation_bookmark(previous, &present_current)
        {
            self.investigation_override = None;
        }
        self.reset_copy_feedback(cx);
    }

    fn sync_deployed_scope(&mut self, cx: &mut Cx, previous: Option<&Filter>, filter: &Filter) {
        self.topology_worker.set_deployment_count(None);
        if previous.is_some_and(|old| old.class != filter.class) {
            self.invalidate_topology_scope();
            self.reset_explorer(cx);
            self.explore_failed = None;
        }
    }
    fn clears_investigation_bookmark(previous: Option<&Filter>, accepted: &Filter) -> bool {
        previous != Some(accepted)
    }

    pub(super) fn sync_filter_inputs(&self, cx: &mut Cx, filter: &Filter) {
        let search = self.ui.text_input(cx, ids!(search_input));
        if search.text() != filter.query {
            search.set_text(cx, &filter.query);
        }
        for controls in &FACET_CONTROLS {
            let input = self.ui.text_input(cx, controls.input);
            let value = controls.value(filter).unwrap_or_default();
            if input.text() != value {
                input.set_text(cx, value);
            }
        }
        let key = filter.tag.as_ref().map_or("", |tag| tag.key.as_str());
        let value = filter.tag.as_ref().and_then(|tag| tag.value.as_deref());
        let tag_key = self.ui.text_input(cx, ids!(tag_key_input));
        if tag_key.text() != key {
            tag_key.set_text(cx, key);
        }
        let tag_value = self.ui.text_input(cx, ids!(tag_value_input));
        let tag_value_text = value.unwrap_or_default();
        if tag_value.text() != tag_value_text {
            tag_value.set_text(cx, tag_value_text);
        }
        self.ui
            .check_box(cx, ids!(tag_value_exact))
            .set_active(cx, value.is_some(), Animate::No);
    }

    pub(super) fn request_selection(&mut self, cx: &mut Cx, row: crate::data::Row) -> bool {
        if self.shutting_down {
            return false;
        }
        self.navigation.pending = None;
        if self.explore_active() {
            let changed = self.explore_select_row(cx, row);
            self.refresh(cx);
            return changed;
        }
        let result = if self.view_mode == ViewMode::Graph && self.topology_graph().is_some() {
            Ok(())
        } else {
            self.enqueue_expansion(&row, false)
        };
        let changed = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.apply_selection_result(cx, row, result));
        if changed {
            self.investigation_override = None;
            self.reset_copy_feedback(cx);
        }
        self.refresh(cx);
        changed
    }

    pub(super) fn request_graph_selection(&mut self, cx: &mut Cx, row: crate::data::Row) -> bool {
        if self.shutting_down {
            return false;
        }
        let result = self.enqueue_expansion(&row, false);
        let changed = self
            .table(cx)
            .borrow_mut::<ResourceTable>()
            .is_some_and(|mut table| table.apply_selection_result(cx, row, result));
        if changed {
            self.investigation_override = None;
            self.reset_copy_feedback(cx);
        }
        self.refresh(cx);
        changed
    }

    pub(super) fn enqueue_expansion(
        &self,
        row: &crate::data::Row,
        wiring: bool,
    ) -> Result<(), String> {
        let request = inventory_read::model::GraphNode {
            account: row.account.clone(),
            region: row.region.clone(),
            kind: row.kind.clone(),
            id: row.id.clone(),
        };
        self.worker.as_ref().map_or_else(
            || Err("inventory worker is not running".to_owned()),
            |worker| worker.expand_wired(request, wiring).map_err(String::from),
        )
    }
    pub(super) fn request_expansion(&mut self, cx: &mut Cx) {
        let Some(row) = self
            .table(cx)
            .borrow::<ResourceTable>()
            .and_then(|table| table.selected_row())
        else {
            return;
        };
        if let Err(error) = self.enqueue_expansion(&row, false)
            && let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>()
        {
            table.graph_request_failed(cx, error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_refresh_of_the_same_scope_then_the_bookmarked_investigation_is_kept() {
        let scope = Filter {
            query: "vpc".to_owned(),
            ..Filter::default()
        };
        assert!(!App::clears_investigation_bookmark(Some(&scope), &scope));
    }

    #[test]
    fn given_a_new_scope_then_the_bookmarked_investigation_is_released() {
        let previous = Filter {
            query: "vpc".to_owned(),
            ..Filter::default()
        };
        let next = Filter {
            query: "subnet".to_owned(),
            ..Filter::default()
        };
        assert!(App::clears_investigation_bookmark(Some(&previous), &next));
    }
}
