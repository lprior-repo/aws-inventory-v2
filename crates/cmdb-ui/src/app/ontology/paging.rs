use super::{App, PANEL_ROWS, RELATION_ROWS, Row, Selection, count};
use inventory_relationships::neighborhood::page;
use inventory_relationships::topology::Browse;
use makepad_widgets::{
    Actions, ButtonWidgetRefExt, Cx, LabelWidgetRefExt, LiveId, TextInputWidgetRefExt,
    ViewWidgetRefExt, WidgetRef, dvec2, ids,
};
use std::num::NonZeroUsize;
use std::ops::Range;

pub(super) struct Controls {
    root: &'static [LiveId],
    first: &'static [LiveId],
    previous: &'static [LiveId],
    range: &'static [LiveId],
    next: &'static [LiveId],
    last: &'static [LiveId],
    size: usize,
}

pub(super) const TYPES: Controls = Controls {
    root: ids!(ontology_types_pager),
    first: ids!(ontology_types_first),
    previous: ids!(ontology_types_prev),
    range: ids!(ontology_types_range),
    next: ids!(ontology_types_next),
    last: ids!(ontology_types_last),
    size: RELATION_ROWS,
};

pub(super) const MEMBERS: Controls = Controls {
    root: ids!(ontology_members_pager),
    first: ids!(ontology_members_first),
    previous: ids!(ontology_members_prev),
    range: ids!(ontology_members_range),
    next: ids!(ontology_members_next),
    last: ids!(ontology_members_last),
    size: PANEL_ROWS,
};

impl Controls {
    pub(super) fn show(
        &self,
        ui: &WidgetRef,
        cx: &mut Cx,
        total: usize,
        requested: &mut usize,
    ) -> Range<usize> {
        let width = NonZeroUsize::new(self.size).unwrap_or(NonZeroUsize::MIN);
        let current = page(total, *requested, width);
        *requested = current.range.start / width;
        ui.widget(cx, self.root).set_visible(cx, total > self.size);
        if total > self.size {
            let label = format!(
                "{}–{} of {}",
                count(current.range.start.saturating_add(1)),
                count(current.range.end),
                count(total)
            );
            ui.label(cx, self.range).set_text(cx, &label);
            for id in [self.first, self.previous] {
                ui.button(cx, id)
                    .set_enabled(cx, current.previous.is_some());
            }
            for id in [self.next, self.last] {
                ui.button(cx, id).set_enabled(cx, current.next.is_some());
            }
        }
        current.range
    }

    pub(super) fn hide(&self, ui: &WidgetRef, cx: &mut Cx) {
        ui.widget(cx, self.root).set_visible(cx, false);
    }

    fn action(&self, ui: &WidgetRef, cx: &mut Cx, actions: &Actions, current: &mut usize) -> bool {
        if !ui.widget(cx, self.root).visible() {
            return false;
        }
        let clicked = |id: &[LiveId]| ui.button(cx, id).clicked(actions);
        if clicked(self.first) {
            *current = 0;
            return true;
        }
        if clicked(self.previous) {
            *current = (*current).saturating_sub(1);
            return true;
        }
        if clicked(self.next) {
            *current = (*current).saturating_add(1);
            return true;
        }
        if clicked(self.last) {
            *current = usize::MAX;
            return true;
        }
        false
    }
}

impl App {
    pub(in crate::app) fn back_from_relation(&mut self, cx: &mut Cx) {
        self.clear_member_search(cx);
        if let Some(previous) = self.ontology.return_selection.take() {
            self.ontology.selection = previous.selection;
            self.ontology.panel = previous.panel;
            self.ontology.resource_page = previous.page;
            self.ontology.resource_query = previous.query;
            self.ui
                .text_input(cx, ids!(ontology_member_search))
                .set_text(cx, &self.ontology.resource_query);
        } else {
            self.ontology.selection = Selection::default();
        }
        self.ontology.prune_selection();
        self.reset_panel_scroll(cx);
        self.sync_ontology(cx);
    }

    pub(super) fn handle_ontology_pages(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        if self.ui.button(cx, ids!(ontology_back)).clicked(actions) {
            self.back_from_relation(cx);
            return true;
        }
        if TYPES.action(&self.ui, cx, actions, &mut self.ontology.relation_page)
            || MEMBERS.action(&self.ui, cx, actions, &mut self.ontology.resource_page)
        {
            self.sync_ontology_panel(cx);
            return true;
        }
        false
    }

    pub(super) fn reset_panel_scroll(&self, cx: &mut Cx) {
        self.ui
            .view(cx, ids!(ontology_scroll))
            .set_scroll_pos(cx, dvec2(0., 0.));
    }

    pub(super) fn clear_member_search(&mut self, cx: &mut Cx) {
        self.ontology.resource_page = 0;
        if !self.ontology.resource_query.is_empty() {
            self.ontology.resource_query.clear();
            self.ui
                .text_input(cx, ids!(ontology_member_search))
                .set_text(cx, "");
        }
    }

    pub(super) fn deployed_ontology_rows(
        &mut self,
        cx: &mut Cx,
        kind: &str,
        relation: Option<&crate::ontology::model::KindRelation>,
    ) -> bool {
        let Some((rows, directory)) = &self.ontology.directory else {
            return false;
        };
        let selection = match (relation, self.linked_center(kind)) {
            (Some(edge), _) => Browse::Relation(edge),
            (None, Some(center)) => Browse::Linked { center, kind },
            _ => Browse::Kind(kind),
        };
        let query = self.ontology.resource_query.trim().to_lowercase();
        let (total, entries) = if query.is_empty() {
            let width = NonZeroUsize::new(PANEL_ROWS).unwrap_or(NonZeroUsize::MIN);
            let page = directory.page(selection, self.ontology.resource_page, width);
            MEMBERS.show(&self.ui, cx, page.total, &mut self.ontology.resource_page);
            (page.total, page.entries)
        } else {
            let filtered = directory.browse(selection, |index| {
                rows.get(index)
                    .is_some_and(|row| member_matches(row, &query))
            });
            let range = MEMBERS.show(
                &self.ui,
                cx,
                filtered.len(),
                &mut self.ontology.resource_page,
            );
            (
                filtered.len(),
                filtered.get(range).unwrap_or_default().to_vec(),
            )
        };
        let show_search = total > PANEL_ROWS || !self.ontology.resource_query.is_empty();
        self.ui
            .widget(cx, ids!(ontology_member_search))
            .set_visible(cx, show_search);
        let (sources, destinations): (Vec<_>, Vec<_>) = entries
            .iter()
            .map(|entry| {
                (
                    rows.get(entry.source).cloned(),
                    entry.destination.and_then(|index| rows.get(index)).cloned(),
                )
            })
            .unzip();
        let hint = match (query.is_empty(), total) {
            (false, 0) => "No matching names or IDs".to_owned(),
            (false, n) => cmdb_ui::naming::items(n, "match", "matches"),
            (true, 0) => "No deployed resources in this selection".to_owned(),
            _ if destinations.iter().any(Option::is_some) => {
                "Explore either end · Right-click for actions".to_owned()
            }
            _ => "Click to explore · Right-click for actions".to_owned(),
        };
        self.set_list_note(cx, Some(hint));
        self.set_ontology_rows(cx, &[], sources, destinations);
        true
    }
}

fn member_matches(row: &Row, query: &str) -> bool {
    [&row.name, &row.id, &row.region, &row.account]
        .iter()
        .any(|field| {
            if query.is_empty() {
                return true;
            }
            if query.is_ascii() && field.is_ascii() {
                field
                    .as_bytes()
                    .windows(query.len())
                    .any(|part| part.eq_ignore_ascii_case(query.as_bytes()))
            } else {
                field.to_lowercase().contains(query)
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_filter_matches_full_arns_while_preserving_international_names() {
        let row = Row {
            name: "Ärzte".into(),
            id: "arn:aws:iam::111111111111:role/Provisioner".into(),
            region: "global".into(),
            ..Default::default()
        };
        for query in ["", "ärzte", "provisioner", "role/prov", "global"] {
            assert!(member_matches(&row, query));
        }
        assert!(!member_matches(&row, "unrelated"));
    }
}
