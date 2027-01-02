use crate::data::Row;
use crate::palette::{contains_search, search_key};
use crate::table::{ChangedWithin, ResourceTable};
use cmdb_ui::naming::{grouped, items};
use inventory_read::model::TagFilter;
use makepad_widgets::{
    Actions, Animate, Apply, Area, ButtonAction, ButtonWidgetExt, CheckBoxWidgetExt, Cx, Cx2d,
    DVec2, DrawStep, DrawStepApi, Event, LabelWidgetExt, LabelWidgetRefExt, LiveId, PortalList,
    PortalListWidgetExt, PortalListWidgetRefExt, Scope, Script, ScriptApply, ScriptDeriveMarker,
    ScriptHook, ScriptNew, ScriptObject, ScriptTypeId, ScriptTypeProps, ScriptValue, ScriptVm,
    ScriptVmCx, TextInputWidgetExt, Vec2d, View, Walk, Widget, WidgetActionsApi, WidgetNode,
    WidgetRef, WidgetRegister, WidgetUid, id, ids, live_id, register_widget, script_proto_build_c,
    script_proto_inner, script_type_check_c,
};
use std::collections::HashMap;

mod ui;
pub use ui::script_mod;

// A repeated observation of the same pair on one resource is one result, not two.
pub(crate) fn counts<'a>(
    rows: impl Iterator<Item = &'a Row>,
) -> impl Iterator<Item = ((&'a str, &'a str), usize)> {
    let mut counts = HashMap::<(&str, &str), (usize, usize)>::new();
    for (index, row) in rows.enumerate() {
        count_row_tags(&mut counts, index, &row.tags);
    }
    counts.into_iter().map(|(pair, (count, _))| (pair, count))
}

fn count_row_tags<'a>(
    counts: &mut HashMap<(&'a str, &'a str), (usize, usize)>,
    index: usize,
    tags: &'a [inventory_read::model::ResourceTag],
) {
    for tag in tags {
        if tag.key.is_empty() {
            continue;
        }
        let pair = (tag.key.as_str(), tag.value.as_str());
        let (count, last) = counts.entry(pair).or_insert((0, usize::MAX));
        if *last != index {
            *count = count.saturating_add(1);
            *last = index;
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Column {
    Name,
    Value,
    #[default]
    Resources,
}

const HEADERS: [(Column, &[LiveId], &str); 3] = [
    (Column::Name, ids!(tags_by_name), "Tag name"),
    (Column::Value, ids!(tags_by_value), "Value"),
    (Column::Resources, ids!(tags_by_count), "Resources"),
];

struct Entry {
    name: String,
    value: String,
    count: usize,
}

impl Entry {
    fn filter(&self) -> TagFilter {
        TagFilter {
            key: self.name.clone(),
            value: Some(self.value.clone()),
        }
    }
}

#[derive(Default)]
struct Directory {
    rows: Vec<Entry>,
    matches: Vec<usize>,
    column: Column,
    reverse: bool,
}

impl Directory {
    fn replace<'a>(&mut self, rows: impl Iterator<Item = &'a Row>) {
        self.rows.clear();
        self.rows
            .extend(counts(rows).map(|((name, value), count)| Entry {
                name: name.to_owned(),
                value: value.to_owned(),
                count,
            }));
        self.sort();
    }

    fn sort(&mut self) {
        self.rows.sort_unstable_by(|a, b| {
            let order = match self.column {
                Column::Name => a.name.cmp(&b.name),
                Column::Value => a.value.cmp(&b.value),
                Column::Resources => b.count.cmp(&a.count),
            };
            let inner_order = if self.reverse { order.reverse() } else { order };
            let tie = if self.reverse {
                b.name.cmp(&a.name).then_with(|| b.value.cmp(&a.value))
            } else {
                a.name.cmp(&b.name).then_with(|| a.value.cmp(&b.value))
            };
            inner_order.then_with(|| tie)
        });
    }

    fn search(&mut self, name: &str, value: &str, blank: bool) {
        let trimmed_name = search_key(name.trim());
        let trimmed_value = search_key(value.trim());
        self.matches.clear();
        self.matches.extend(
            self.rows
                .iter()
                .enumerate()
                .filter(|(_, row)| {
                    contains_search(&row.name, &trimmed_name)
                        && if blank {
                            row.value.is_empty()
                        } else {
                            contains_search(&row.value, &trimmed_value)
                        }
                })
                .map(|(index, _)| index),
        );
    }

    fn entry(&self, position: usize) -> Option<&Entry> {
        self.rows.get(*self.matches.get(position)?)
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct TagsPanel {
    #[deref]
    view: View,
    #[rust]
    directory: Directory,
    #[rust]
    generation: u64,
    #[rust]
    unavailable: Option<&'static str>,
    #[rust]
    unsourced: Vec<String>,
}

struct TagSummary {
    filtered: bool,
    tagged: usize,
    incomplete: bool,
    visible: usize,
    unsourced: Vec<String>,
}

fn stored_unsourced_kinds<'a>(
    declared: &'a [String],
    rows: impl Iterator<Item = &'a Row>,
) -> Vec<String> {
    let declared = declared
        .iter()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>();
    rows.map(|row| row.kind.as_str())
        .filter(|kind| declared.contains(kind))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

impl TagsPanel {
    pub(crate) fn sync_table(&mut self, cx: &mut Cx, table: &ResourceTable) {
        let filter = table.filter();
        let filtered = filter != crate::data::Filter::default()
            || table.changed_within() != ChangedWithin::Any;
        self.view
            .button(cx, ids!(tags_show_all))
            .set_visible(cx, filtered);
        self.unavailable = unavailable_reason(table, &filter);
        let mut tagged = 0_usize;
        let mut incomplete = false;
        let declared = table
            .estate()
            .unsourced_tag_kinds
            .as_deref()
            .unwrap_or_default();
        self.unsourced.clear();
        if self.unavailable.is_none() {
            let rows = table.display_rows().inspect(|row| {
                tagged = tagged.saturating_add(usize::from(row_has_tag_key(row)));
                incomplete |= row_tags_incomplete(row);
            });
            self.directory.replace(rows);
            self.unsourced = stored_unsourced_kinds(declared, table.display_rows());
            self.write_tag_summary(
                cx,
                TagSummary {
                    filtered,
                    tagged,
                    incomplete,
                    visible: table.visible_len(),
                    unsourced: self.unsourced.clone(),
                },
            );
        } else {
            self.directory.rows.clear();
        }
        self.view
            .label(cx, ids!(tags_summary))
            .set_visible(cx, self.unavailable.is_none());
        self.view
            .label(cx, ids!(tags_unsourced))
            .set_visible(cx, self.unavailable.is_none() && !self.unsourced.is_empty());
        self.view.label(cx, ids!(tags_unsourced)).set_text(
            cx,
            &format!(
                "Tags not collected for {} because the catalog has no tag source: {}",
                items(self.unsourced.len(), "resource type", "resource types"),
                self.unsourced.join(", ")
            ),
        );
        self.refresh(cx);
    }

    fn write_tag_summary(&mut self, cx: &mut Cx, summary: TagSummary) {
        let TagSummary {
            filtered,
            tagged,
            incomplete,
            visible,
            unsourced,
        } = summary;
        let total = items(visible, "resource", "resources");
        let scope = if filtered { " in this view" } else { "" };
        let mut notes = String::new();
        if incomplete {
            notes.push_str("  ·  Some tags may be missing.");
        }
        if !unsourced.is_empty() {
            notes.push_str(&format!(
                "  ·  No tag source for {}.",
                items(unsourced.len(), "resource type", "resource types")
            ));
        }
        let note = notes.as_str();
        self.view.label(cx, ids!(tags_summary)).set_text(
            cx,
            &format!(
                "Tags recorded on {} of {total}{scope}.{note}",
                number(tagged)
            ),
        );
    }

    fn refresh(&mut self, cx: &mut Cx) {
        self.generation = self.generation.wrapping_add(1);
        let name = self.view.text_input(cx, ids!(find_tag_name)).text();
        let value = self.view.text_input(cx, ids!(find_tag_value)).text();
        let blank = self.view.check_box(cx, ids!(tags_blank)).active(cx);
        self.directory.search(&name, &value, blank);
        self.view
            .button(cx, ids!(tags_clear))
            .set_enabled(cx, !name.is_empty() || !value.is_empty() || blank);
        let matches = self.directory.matches.len();
        let total = self.directory.rows.len();
        let results = self.view.label(cx, ids!(tags_results));
        results.set_visible(cx, self.unavailable.is_none() && total != matches);
        results.set_text(
            cx,
            &if total == matches {
                items(total, "tag combination", "tag combinations")
            } else {
                format!("{} of {} tag combinations", number(matches), number(total))
            },
        );
        for (column, id, title) in HEADERS {
            let heading = self.view.button(cx, id);
            if column == self.directory.column {
                let down = (column == Column::Resources) != self.directory.reverse;
                heading.set_text(cx, &format!("{title} {}", if down { "↓" } else { "↑" }));
            } else {
                heading.set_text(cx, title);
            }
        }
        let empty = self.view.label(cx, ids!(tags_empty));
        empty.set_visible(cx, matches == 0);
        if matches == 0 {
            let message = match self.unavailable {
                Some(reason) => reason,
                None if total == 0 => "No tags were recorded for these resources.",
                None => "No matching tags. Try another name or value, or clear the search.",
            };
            empty.set_text(cx, message);
        }
        let list = self.view.portal_list(cx, ids!(tag_list));
        list.stop_scrolling();
        list.set_first_id_and_scroll(0, 0.0);
        self.view
            .widget(cx, ids!(tags_table))
            .set_visible(cx, matches > 0);
        self.view.redraw(cx);
    }

    pub(crate) fn clear_search(&mut self, cx: &mut Cx) {
        for id in [ids!(find_tag_name), ids!(find_tag_value)] {
            self.view.text_input(cx, id).set_text(cx, "");
        }
        self.view
            .check_box(cx, ids!(tags_blank))
            .set_active(cx, false, Animate::No);
        self.refresh(cx);
    }

    pub(crate) fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) -> Option<TagFilter> {
        if self.view.button(cx, ids!(tags_clear)).clicked(actions) {
            self.clear_search(cx);
            return None;
        }
        let name = self.view.text_input(cx, ids!(find_tag_name));
        let value = self.view.text_input(cx, ids!(find_tag_value));
        let blank = self.view.check_box(cx, ids!(tags_blank));
        if let Some((column, _, _)) = HEADERS
            .into_iter()
            .find(|(_, id, _)| self.view.button(cx, id).clicked(actions))
        {
            self.directory.reverse = column == self.directory.column && !self.directory.reverse;
            self.directory.column = column;
            self.directory.sort();
            self.refresh(cx);
            return None;
        }
        let refresh = if let Some(only_blank) = blank.changed(actions) {
            if only_blank {
                value.set_text(cx, "");
            }
            true
        } else if value.changed(actions).is_some() {
            blank.set_active(cx, false, Animate::No);
            true
        } else {
            name.changed(actions).is_some()
        };
        if refresh {
            self.refresh(cx);
        }
        if name.returned(actions).is_some() || value.returned(actions).is_some() {
            return self.directory.entry(0).map(Entry::filter);
        }
        let list = self.view.portal_list(cx, ids!(tag_list));
        for (position, item) in list.items_with_actions(actions) {
            let button = item.widget(cx, ids!(view_tag_resources));
            let Some(click) = actions.find_widget_action(button.widget_uid()) else {
                continue;
            };
            if matches!(click.cast(), ButtonAction::Clicked(_))
                && click.data.as_ref()?.downcast_ref::<(u64, usize)>()?
                    == &(self.generation, position)
                && list.drawn_slot(position).is_some()
            {
                return self.directory.entry(position).map(Entry::filter);
            }
        }
        None
    }
}

fn row_has_tag_key(row: &Row) -> bool {
    row.tags.iter().any(|tag| !tag.key.is_empty())
}

fn row_tags_incomplete(row: &Row) -> bool {
    row.tags_truncated
        || row
            .tag_observation
            .as_ref()
            .is_none_or(|observation| observation.coverage != cmdb_view::TagCoverage::Complete)
}

fn unavailable_reason(table: &ResourceTable, filter: &crate::data::Filter) -> Option<&'static str> {
    if table.inventory_error().is_some() || (!table.can_drill() && table.estate_error().is_some()) {
        return Some("Couldn’t load tags. Refresh the inventory to try again.");
    }
    if !table.can_drill() || table.more_pending() {
        return Some("Loading tags from inventory…");
    }
    if !filter.class.is_deployment_scope() {
        return Some("Choose Resources to browse tags.");
    }
    None
}

// Keep the empty-value chip distinct from real values without changing ordinary labels.
fn tag_value_text(value: &str) -> std::borrow::Cow<'_, str> {
    if value == "No value"
        || value.starts_with('"')
        || value.trim() != value
        || value.chars().any(char::is_control)
    {
        std::borrow::Cow::Owned(format!("{value:?}"))
    } else {
        std::borrow::Cow::Borrowed(value)
    }
}

fn number(value: usize) -> String {
    grouped(u64::try_from(value).unwrap_or(u64::MAX))
}

impl TagsPanel {
    fn draw_tag_rows(&self, cx: &mut Cx2d, list: &mut PortalList) {
        while let Some(position) = list.next_visible_item(cx) {
            let Some(entry) = self.directory.entry(position) else {
                continue;
            };
            let item = list.item(cx, position, id!(TagRow));
            item.label(cx, ids!(tag_name)).set_text(cx, &entry.name);
            let value = item.label(cx, ids!(tag_value));
            value.set_visible(cx, !entry.value.is_empty());
            value.set_text(cx, &tag_value_text(&entry.value));
            item.widget(cx, ids!(tag_blank))
                .set_visible(cx, entry.value.is_empty());
            item.label(cx, ids!(tag_count))
                .set_text(cx, &number(entry.count));
            item.widget(cx, ids!(view_tag_resources))
                .set_action_data((self.generation, position));
            item.draw_all_unscoped(cx);
        }
    }
}

impl Widget for TagsPanel {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            let portal = step.as_portal_list();
            let Some(mut list) = portal.borrow_mut() else {
                continue;
            };
            list.set_item_range(cx, 0, self.directory.matches.len());
            self.draw_tag_rows(cx, &mut list);
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}

#[cfg(test)]
mod tests;
