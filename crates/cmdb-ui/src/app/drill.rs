use super::*;
use inventory_read::model::TagFilter;

pub(super) fn hub_filter(id: &str) -> Option<TagFilter> {
    let (n, pair) = id.strip_prefix("tag-hub:")?.split_once(':')?;
    let (key, value) = pair.split_at_checked(n.parse().ok()?)?;
    Some(TagFilter {
        key: key.into(),
        value: Some(value.into()),
    })
}

impl App {
    pub(super) fn handle_tag_controls(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        estate: bool,
    ) -> bool {
        let (toggle, field) = if estate {
            (ids!(estate_tags), ids!(estate_tag_search))
        } else {
            (ids!(ontology_tags), ids!(ontology_tag_search))
        };
        if self.ui.button(cx, toggle).clicked(actions) {
            self.tag_mode = !self.tag_mode;
            self.tag_query.clear();
            for id in [ids!(estate_tag_search), ids!(ontology_tag_search)] {
                self.ui.text_input(cx, id).set_text(cx, "");
            }
            return true;
        }
        if let Some(q) = self.ui.text_input(cx, field).changed(actions) {
            self.tag_query = q;
            let other = if estate {
                ids!(ontology_tag_search)
            } else {
                ids!(estate_tag_search)
            };
            self.ui.text_input(cx, other).set_text(cx, &self.tag_query);
            return true;
        }
        false
    }

    pub(super) fn open_tag(&mut self, cx: &mut Cx, tag: TagFilter) {
        self.set_changed_within(cx, ChangedWithin::Any);
        let class = self.filter(cx).class;
        self.open_inventory_filter(
            cx,
            Filter {
                class,
                tag: Some(tag),
                ..Default::default()
            },
        );
    }

    pub(super) fn drill_mouse(&mut self, cx: &mut Cx, m: &MouseDownEvent) -> bool {
        if self.palette_open(cx) {
            self.last_resource = None;
            return false;
        }
        let right = m.button == MouseButton::SECONDARY
            || (m.button == MouseButton::PRIMARY && m.modifiers.control);
        if !right && (self.view_mode != ViewMode::Table || m.button != MouseButton::PRIMARY) {
            return false;
        }
        let key = match self.view_mode {
            ViewMode::Estate => self
                .ui
                .widget(cx, ids!(estate_canvas))
                .borrow::<crate::dag::estate::EstateMap>()
                .and_then(|map| map.resource_at(cx, m.abs)),
            ViewMode::Graph => self
                .ui
                .widget(cx, ids!(dag))
                .borrow::<crate::dag::widget::DagView>()
                .and_then(|map| map.resource_at(cx, m.abs)),
            ViewMode::Table if !self.sql_action.is_open() => self
                .table(cx)
                .borrow::<ResourceTable>()
                .filter(|table| table.can_drill())
                .and_then(|table| table.resource_at(cx, m.abs)),
            ViewMode::Ontology => self.ontology_target(cx, m.abs),
            _ => None,
        };
        let Some(key) = key else {
            self.last_resource = None;
            return false;
        };
        if let Some(tag) = hub_filter(&key) {
            self.open_tag(cx, tag);
            return true;
        }
        let class = self.filter(cx).class;
        if !class.is_deployment_scope() {
            return false;
        }
        let row = self
            .table(cx)
            .borrow::<ResourceTable>()
            .and_then(|table| table.estate().nodes.iter().find(|r| r.key == key).cloned());
        let Some(row) = row else { return false };
        if right {
            self.last_resource = None;
            self.set_changed_within(cx, ChangedWithin::Any);
            self.open_inventory_filter(
                cx,
                Filter {
                    class,
                    account: Some(row.account),
                    region: Some(row.region),
                    kind: Some(row.kind),
                    query: format!("id={}", row.id),
                    ..Default::default()
                },
            );
            return true;
        }
        if self
            .last_resource
            .take()
            .is_some_and(|(old, t)| old == key && (0.0..=0.5).contains(&(m.time - t)))
        {
            self.request_selection(cx, row);
            self.open_relationships(cx);
            return true;
        }
        self.last_resource = Some((key, m.time));
        false
    }
}
