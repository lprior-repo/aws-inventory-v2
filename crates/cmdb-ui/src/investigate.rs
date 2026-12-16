mod fields;
mod presentation;
mod tree;
mod worker;

use inventory_read::model::GraphNode;
use makepad_widgets::*;
use presentation::{format_utc, identity_string, same_identity, state_message};
use std::collections::BTreeSet;
pub use tree::InvestigationRecord;
use tree::{DiffKind, FieldDiff, MAX_DETAIL_TEXT_BYTES, VisibleNode, compare_values};
use worker::{InvestigationReader, ReaderEvent, RequestData};

/// Horizontal step per tree level; matches the 18px column the connector shader draws.
const TREE_INDENT_STEP: f64 = 18.0;
/// Deepest indent in levels. Deeper rows would leave the label no room in the
/// name column, so the indent stops here and the type column stays aligned.
const TREE_MAX_INDENT_LEVELS: usize = 8;
/// Indent plus label width, so the type column lines up at every depth.
const TREE_NAME_COLUMN: f64 = 242.0;

mod ui;
pub use ui::script_mod;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum PanelState {
    #[default]
    Empty,
    Loading,
    Ready,
    Missing,
    Oversized,
    Failed,
}

#[derive(Script, ScriptHook, Widget)]
pub struct InvestigationPanel {
    #[deref]
    view: View,
    #[rust]
    reader: Option<InvestigationReader>,
    #[rust]
    database_url: Option<String>,
    #[rust]
    node: Option<GraphNode>,
    #[rust]
    generation: u64,
    #[rust]
    record: Option<InvestigationRecord>,
    #[rust]
    state: PanelState,
    #[rust]
    error: String,
    #[rust]
    baseline_delta_text: String,
    #[rust]
    search: String,
    #[rust]
    expanded: BTreeSet<String>,
    #[rust]
    selected_path: String,
    #[rust]
    rows: Vec<VisibleNode>,
    #[rust]
    pinned_record: Option<InvestigationRecord>,
    #[rust]
    differences: Vec<FieldDiff>,
    #[rust]
    comparison_complete: bool,
    #[rust]
    difference_index: usize,
    #[rust]
    pressed: Option<usize>,
    #[rust]
    hover: Option<usize>,
}

impl InvestigationPanel {
    pub fn set_database_url(&mut self, cx: &mut Cx, url: Option<&str>) {
        let next = url.map(str::to_owned);
        if self.database_url == next {
            return;
        }
        self.database_url = next;
        self.pinned_record = None;
        self.differences.clear();
        self.difference_index = 0;
        self.comparison_complete = false;
        self.reload(cx);
    }

    pub fn set_resource(&mut self, cx: &mut Cx, node: Option<GraphNode>) {
        if self.node == node {
            return;
        }
        self.node = node;
        self.baseline_delta_text = "No baseline".to_owned();
        self.view
            .label(cx, ids!(baseline_delta))
            .set_text(cx, &self.baseline_delta_text);
        self.reload(cx);
    }

    pub fn reload(&mut self, cx: &mut Cx) {
        self.generation = self.generation.wrapping_add(1);
        self.record = None;
        self.differences.clear();
        self.difference_index = 0;
        self.comparison_complete = false;
        self.rows.clear();
        self.expanded.clear();
        self.selected_path = "$".to_owned();
        self.error.clear();
        self.search.clear();
        self.view
            .text_input(cx, ids!(record_search))
            .set_text(cx, "");
        self.state = if self.node.is_some() {
            PanelState::Loading
        } else {
            PanelState::Empty
        };
        self.request_read(cx);
        self.sync_labels(cx);
        self.view.redraw(cx);
    }

    pub fn poll(&mut self, cx: &mut Cx) {
        let Some(reader) = &self.reader else { return };
        let (events, stopped) = reader.drain();
        if events.is_empty() && !stopped {
            return;
        }
        for event in events {
            if !event.applies_to(self.generation) {
                continue;
            }
            match event {
                ReaderEvent::Cleared { .. } => {
                    self.state = PanelState::Empty;
                    self.record = None;
                }
                ReaderEvent::Loaded { record, .. } => {
                    if record.value.is_some() {
                        self.state = PanelState::Ready;
                        self.expanded.insert("$".to_owned());
                        self.selected_path = "$".to_owned();
                    } else {
                        self.state = PanelState::Oversized;
                    }
                    let status = match (self.state, record.fields.unavailable_reason()) {
                        (PanelState::Ready, None) => "Record ready",
                        (PanelState::Ready, Some(_)) => "Record ready · field IDs only",
                        _ => "Metadata ready · value too large",
                    };
                    self.record = Some(record);
                    self.set_record_status(cx, status);
                    self.refresh_comparison();
                    self.rebuild_rows();
                }
                ReaderEvent::Missing { .. } => {
                    self.state = PanelState::Missing;
                    self.record = None;
                    self.rows.clear();
                    self.set_record_status(cx, "Record not found");
                }
                ReaderEvent::Failed { error, .. } => {
                    self.read_failed(cx, error);
                }
                ReaderEvent::Stopped { error } => {
                    self.reader = None;
                    self.read_failed(cx, error);
                }
            }
        }
        if stopped {
            self.reader = None;
            if self.state == PanelState::Loading {
                self.read_failed(cx, "The investigation reader stopped".to_owned());
            }
        }
        self.sync_labels(cx);
        self.view.redraw(cx);
    }

    pub fn copy_selected_value(&self, cx: &mut Cx) -> bool {
        let Some(text) = self
            .record
            .as_ref()
            .and_then(|record| record.pretty_value(&self.selected_path))
        else {
            return false;
        };
        cx.copy_to_clipboard(&text);
        true
    }

    pub fn copy_full_record(&self, cx: &mut Cx) -> bool {
        let Some(text) = self
            .record
            .as_ref()
            .and_then(InvestigationRecord::pretty_record)
        else {
            return false;
        };
        cx.copy_to_clipboard(&text);
        true
    }

    pub fn current_record(&self) -> Option<&InvestigationRecord> {
        self.record.as_ref()
    }

    pub fn pinned_record(&self) -> Option<&InvestigationRecord> {
        self.pinned_record.as_ref()
    }

    pub fn set_baseline_delta(&mut self, cx: &mut Cx, delta: &str) {
        if self.baseline_delta_text == delta {
            return;
        }
        self.baseline_delta_text = delta.to_owned();
        self.view
            .label(cx, ids!(baseline_delta))
            .set_text(cx, delta);
    }

    fn read_failed(&mut self, cx: &mut Cx, error: String) {
        if self.node.is_none() {
            return;
        }
        self.state = PanelState::Failed;
        self.error = error;
        self.record = None;
        self.rows.clear();
        self.set_record_status(cx, "Record unavailable");
    }

    /// Sets the record status message, and shows its pill only while there is text.
    fn set_record_status(&self, cx: &mut Cx, text: &str) {
        self.view
            .label(cx, ids!(record_action_status))
            .set_text(cx, text);
        self.view
            .widget(cx, ids!(record_status_pill))
            .set_visible(cx, !text.is_empty());
    }

    fn request_read(&mut self, cx: &mut Cx) {
        if self.reader.is_none() {
            match InvestigationReader::start(SignalToUI::default()) {
                Ok(reader) => self.reader = Some(reader),
                Err(error) => {
                    self.read_failed(
                        cx,
                        format!("Could not start the investigation reader: {error}"),
                    );
                    return;
                }
            }
        }
        if let Some(reader) = &self.reader {
            reader.request(Some(RequestData {
                generation: self.generation,
                database_url: self.database_url.clone(),
                node: self.node.clone(),
            }));
        }
        if self.node.is_some() && self.database_url.is_some() {
            self.state = PanelState::Loading;
            self.set_record_status(cx, "Loading…");
        }
    }

    fn rebuild_rows(&mut self) {
        self.rows = self
            .record
            .as_ref()
            .map(|record| record.visible_nodes(&self.search, &self.expanded))
            .unwrap_or_default();
        if !self.rows.iter().any(|row| row.path == self.selected_path) {
            self.selected_path = "$".to_owned();
        }
    }

    fn refresh_comparison(&mut self) {
        self.differences.clear();
        self.difference_index = 0;
        self.comparison_complete = false;
        let Some(pinned) = self.pinned_record.as_ref() else {
            return;
        };
        let Some(current) = self.record.as_ref() else {
            return;
        };
        let (Some(before), Some(after)) = (pinned.value.as_ref(), current.value.as_ref()) else {
            return;
        };
        let result = compare_values(before, after);
        self.differences = result.differences;
        self.comparison_complete = result.complete;
    }

    fn select_difference(&mut self, cx: &mut Cx, index: usize) {
        if self.differences.is_empty() {
            return;
        }
        self.difference_index = index.min(self.differences.len().saturating_sub(1));
        let Some(path) = self
            .differences
            .get(self.difference_index)
            .map(|diff| diff.path.clone())
        else {
            return;
        };
        let (search, selected) = reveal_difference(
            self.record.as_ref(),
            &self.search,
            &mut self.expanded,
            &path,
        );
        if search != self.search {
            self.view
                .text_input(cx, ids!(record_search))
                .set_text(cx, &search);
        }
        self.search = search;
        self.selected_path = selected;
        self.rebuild_rows();
        self.sync_labels(cx);
        self.view.redraw(cx);
    }

    fn sync_labels(&mut self, cx: &mut Cx) {
        let can_trace = self
            .pinned_record
            .as_ref()
            .zip(self.record.as_ref())
            .is_some_and(|(pin, current)| {
                !same_identity(pin, current) && pin.value.is_some() && current.value.is_some()
            });
        self.view
            .button(cx, ids!(trace_comparison))
            .set_enabled(cx, can_trace);
        let view = &self.view;
        let title = match &self.record {
            Some(record) => record.name.as_deref().unwrap_or(&record.id),
            None => match self.state {
                PanelState::Loading => "Loading resource…",
                PanelState::Missing => "Resource record not found",
                PanelState::Failed => "Record unavailable",
                _ => "Select a resource",
            },
        };
        view.label(cx, ids!(record_title)).set_text(cx, title);
        // Fact chips: one value label per chip, shown only while a record is loaded.
        view.widget(cx, ids!(record_chips))
            .set_visible(cx, self.record.is_some());
        if let Some(record) = self.record.as_ref() {
            view.label(cx, ids!(chip_kind_value))
                .set_text(cx, &record.kind.to_string());
            view.label(cx, ids!(chip_account_value))
                .set_text(cx, &record.account.to_string());
            view.label(cx, ids!(chip_region_value))
                .set_text(cx, &record.region.to_string());
            view.label(cx, ids!(chip_id_value))
                .set_text(cx, &record.id.to_string());
            view.label(cx, ids!(chip_first_value))
                .set_text(cx, &format_utc(record.first_seen_ms));
            view.label(cx, ids!(chip_last_value))
                .set_text(cx, &format_utc(record.last_changed_ms));
            view.label(cx, ids!(chip_size_value))
                .set_text(cx, &format!("{} bytes", record.record_bytes));
        }
        // Limits on the record, or the load error when there is no record.
        let notes = self.record.as_ref().map_or_else(
            || self.error.clone(),
            |record| {
                let mut notes = Vec::new();
                if record.value.is_none() {
                    notes.push("Value detail limited to 256 KiB".to_owned());
                }
                if let Some(reason) = record.fields.unavailable_reason() {
                    notes.push(format!("Field names unavailable: {reason}"));
                }
                notes.join("  ·  ")
            },
        );
        view.label(cx, ids!(record_facts)).set_text(cx, &notes);
        view.label(cx, ids!(tree_count))
            .set_text(cx, &format!("{} visible entries", self.rows.len()));
        view.label(cx, ids!(search_status)).set_text(
            cx,
            if self.search.is_empty() {
                "Expand a map or array to browse its children"
            } else {
                "Search expands matching paths through the record"
            },
        );
        let pinned = self.pinned_record.as_ref();
        let current = self.record.as_ref();
        if let Some(pin) = pinned {
            let now = current.map_or_else(
                || state_message(self.state, &self.error).to_owned(),
                identity_string,
            );
            let identity = format!(
                "Pinned observation: {} · Current observation: {now}",
                identity_string(pin)
            );
            view.label(cx, ids!(comparison_identity))
                .set_text(cx, &identity);
        }
        let pinned_any = pinned.is_some();
        let difference = self.differences.get(self.difference_index);
        let differing = difference.is_some();
        for id in [
            ids!(comparison_identity),
            ids!(clear_comparison),
            ids!(trace_comparison),
        ] {
            view.widget(cx, id).set_visible(cx, pinned_any);
        }
        for id in [
            ids!(diff_position),
            ids!(comparison_values),
            ids!(diff_previous),
            ids!(diff_next),
        ] {
            view.widget(cx, id).set_visible(cx, differing);
        }
        let comparison = match (pinned, current) {
            (None, _) => "Pin a resource to compare".to_owned(),
            (Some(_), None) => format!(
                "Current observation unavailable: {}",
                state_message(self.state, &self.error)
            ),
            (Some(pin), Some(now)) if same_identity(pin, now) => {
                "Same resource selected · choose another in Inventory".to_owned()
            }
            (Some(pin), Some(_)) if pin.value.is_none() => {
                "Pinned record value exceeds the 256 KiB comparison limit".to_owned()
            }
            (Some(_), Some(now)) if now.value.is_none() => {
                "Current record value exceeds the 256 KiB comparison limit".to_owned()
            }
            (Some(_), Some(_)) if !self.comparison_complete => {
                "Comparison incomplete · field walk exceeds the 10,000 path limit".to_owned()
            }
            (Some(_), Some(_)) => {
                let added = self
                    .differences
                    .iter()
                    .filter(|diff| diff.kind == DiffKind::Added)
                    .count();
                let removed = self
                    .differences
                    .iter()
                    .filter(|diff| diff.kind == DiffKind::Removed)
                    .count();
                let changed = self
                    .differences
                    .iter()
                    .filter(|diff| diff.kind == DiffKind::Changed)
                    .count();
                if self.differences.is_empty() {
                    "No field differences · 0 added · 0 removed · 0 changed".to_owned()
                } else {
                    format!(
                        "Field differences · {added} added · {removed} removed · {changed} changed"
                    )
                }
            }
        };
        view.label(cx, ids!(comparison_summary))
            .set_text(cx, &comparison);
        // The count pills show only for a finished comparison of two values.
        let counts = match (pinned, current) {
            (Some(pin), Some(now))
                if self.comparison_complete
                    && pin.value.is_some()
                    && now.value.is_some()
                    && !same_identity(pin, now) =>
            {
                Some(difference_counts(&self.differences))
            }
            _ => None,
        };
        view.widget(cx, ids!(comparison_counts))
            .set_visible(cx, counts.is_some());
        if let Some([added, removed, changed]) = counts {
            view.label(cx, ids!(pill_added))
                .set_text(cx, &format!("{added} added"));
            view.label(cx, ids!(pill_removed))
                .set_text(cx, &format!("{removed} removed"));
            view.label(cx, ids!(pill_changed))
                .set_text(cx, &format!("{changed} changed"));
        }
        if let Some(diff) = difference {
            let kind = match diff.kind {
                DiffKind::Added => "Added",
                DiffKind::Removed => "Removed",
                DiffKind::Changed => "Changed",
            };
            let display = current.or(pinned).map_or_else(
                || diff.path.clone(),
                |record| record.display_path(&diff.path),
            );
            let position = format!(
                "{kind} · {display} · {} / {}",
                self.difference_index.saturating_add(1),
                self.differences.len()
            );
            view.label(cx, ids!(diff_position)).set_text(cx, &position);
            view.label(cx, ids!(comparison_before))
                .set_text(cx, &format!("A · Pinned value: {}", diff.before));
            view.label(cx, ids!(comparison_after))
                .set_text(cx, &format!("B · Current value: {}", diff.after));
        }

        let selected = self.record.as_ref().and_then(|record| {
            record.value_at(&self.selected_path).map(|value| {
                (
                    record.display_path(&self.selected_path),
                    tree::describe_value(value),
                    record.pretty_value(&self.selected_path),
                )
            })
        });
        if let Some((display, (kind, _preview, _child_count), formatted)) = selected {
            view.label(cx, ids!(selected_path)).set_text(cx, &display);
            view.label(cx, ids!(selected_type)).set_text(cx, kind);
            let mut text = formatted.unwrap_or_default();
            if text.len() > MAX_DETAIL_TEXT_BYTES {
                let mut boundary = MAX_DETAIL_TEXT_BYTES;
                while !text.is_char_boundary(boundary) {
                    boundary = boundary.saturating_sub(1);
                }
                text.truncate(boundary);
                text.push_str("\n\n… preview limited to 96 KiB · Copy value copies the full value");
            }
            view.label(cx, ids!(selected_value)).set_text(cx, &text);
        } else {
            view.label(cx, ids!(selected_path)).set_text(cx, "$");
            view.label(cx, ids!(selected_type))
                .set_text(cx, state_message(self.state, &self.error));
            view.label(cx, ids!(selected_value)).set_text(cx, "");
        }
    }

    fn handle_action_events(&mut self, cx: &mut Cx, actions: &Actions) {
        if let Some(text) = self
            .view
            .text_input(cx, ids!(record_search))
            .changed(actions)
        {
            self.search = text;
            self.rebuild_rows();
            self.sync_labels(cx);
            self.view.redraw(cx);
        }
        if self.view.button(cx, ids!(clear_search)).clicked(actions) {
            self.search.clear();
            self.view
                .text_input(cx, ids!(record_search))
                .set_text(cx, "");
            self.rebuild_rows();
            self.sync_labels(cx);
            self.view.redraw(cx);
        }
        if self.view.button(cx, ids!(copy_value)).clicked(actions) {
            let message = if self.copy_selected_value(cx) {
                "Field copied"
            } else {
                "Value unavailable or too large"
            };
            self.set_record_status(cx, message);
        }
        if self.view.button(cx, ids!(copy_record)).clicked(actions) {
            let message = if self.copy_full_record(cx) {
                "Record copied"
            } else {
                "Record exceeds the 2 MiB JSON copy limit"
            };
            self.set_record_status(cx, message);
        }
        if self.view.button(cx, ids!(pin_comparison)).clicked(actions) {
            if let Some(record) = self.record.as_ref().filter(|record| record.value.is_some()) {
                self.pinned_record = Some(record.clone());
                self.refresh_comparison();
                self.sync_labels(cx);
                self.view.redraw(cx);
            } else {
                self.set_record_status(cx, "Load a record value before pinning");
            }
        }
        if self
            .view
            .button(cx, ids!(clear_comparison))
            .clicked(actions)
        {
            self.pinned_record = None;
            self.differences.clear();
            self.comparison_complete = false;
            self.difference_index = 0;
            self.sync_labels(cx);
            self.view.redraw(cx);
        }
        if self.view.button(cx, ids!(diff_previous)).clicked(actions)
            && !self.differences.is_empty()
        {
            self.select_difference(cx, self.difference_index.saturating_sub(1));
        }
        if self.view.button(cx, ids!(diff_next)).clicked(actions) && !self.differences.is_empty() {
            self.select_difference(
                cx,
                self.difference_index
                    .saturating_add(1)
                    .min(self.differences.len().saturating_sub(1)),
            );
        }
        self.handle_tree_actions(cx, actions);
    }

    fn handle_tree_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let list = self.view.portal_list(cx, ids!(tree_list));
        let mut clicked = None;
        let row_state = (self.hover, self.pressed);
        for (index, item) in list.items_with_actions(actions) {
            // The chevron captures its own press, so it is read as a button click,
            // while a press anywhere else on the row selects it.
            if item.button(cx, ids!(expand)).clicked(actions) {
                clicked = Some((index, true));
            }
            let head = item.view(cx, ids!(row_head));
            if head.finger_hover_in(actions).is_some() && self.hover != Some(index) {
                self.hover = Some(index);
            }
            if head.finger_hover_out(actions).is_some() && self.hover == Some(index) {
                self.hover = None;
            }
            if let Some(down) = head.finger_down(actions)
                && down.device.is_primary_hit()
            {
                self.pressed = Some(index);
            }
            if let Some(up) = head.finger_up(actions) {
                if up.is_over && up.device.is_primary_hit() && self.pressed == Some(index) {
                    clicked = Some((index, false));
                }
                self.pressed = None;
            }
        }
        let Some((index, toggle)) = clicked else {
            if (self.hover, self.pressed) != row_state {
                self.view.redraw(cx);
            }
            return;
        };
        let Some(row) = self.rows.get(index) else {
            return;
        };
        if toggle && row.expandable {
            if !self.expanded.insert(row.path.clone()) {
                self.expanded.remove(&row.path);
            }
        } else {
            self.selected_path.clone_from(&row.path);
        }
        self.rebuild_rows();
        self.sync_labels(cx);
        self.view.redraw(cx);
    }

    fn draw_rows(&self, cx: &mut Cx2d, list: &mut PortalList) {
        if self.rows.is_empty() {
            list.set_item_range(cx, 0, 1);
            // PortalList keeps asking past the range until an item draws nothing.
            while let Some(item_id) = list.next_visible_item(cx) {
                if item_id != 0 {
                    continue;
                }
                let item = list.item(cx, item_id, id!(Empty));
                let message = if self.state == PanelState::Ready && !self.search.is_empty() {
                    "No fields match this search."
                } else {
                    state_message(self.state, &self.error)
                };
                item.label(cx, ids!(empty_tree)).set_text(cx, message);
                item.draw_all_unscoped(cx);
            }
            return;
        }
        list.set_item_range(cx, 0, self.rows.len());
        let needle = self.search.trim().to_lowercase();
        while let Some(index) = list.next_visible_item(cx) {
            let Some(row) = self.rows.get(index) else {
                continue;
            };
            let item = list.item(cx, index, id!(Row));
            let (open, leaf) = match (row.expandable, row.expanded) {
                (false, _) => (0.0, 1.0),
                (true, expanded) => (if expanded { 1.0 } else { 0.0 }, 0.0),
            };
            let mut expand = item.button(cx, ids!(expand));
            script_apply_eval!(cx, expand, { draw_bg +: { open: #(open) leaf: #(leaf) } });
            // Deep paths keep a bounded indent so the label column stays readable.
            let levels = u16::try_from(row.depth.min(TREE_MAX_INDENT_LEVELS)).unwrap_or(0);
            let indent = f64::from(levels) * TREE_INDENT_STEP;
            let mut tree_indent = item.view(cx, ids!(tree_indent));
            let rails = f64::from(row.rails);
            let last = if row.last_sibling { 1.0 } else { 0.0 };
            script_apply_eval!(cx, tree_indent, {
                width: #(indent)
                draw_bg +: { rails: #(rails) last: #(last) }
            });
            let label_width = TREE_NAME_COLUMN - indent;
            let mut label = item.label(cx, ids!(node_label));
            script_apply_eval!(cx, label, { width: #(label_width) });
            label.set_text(cx, &row.label);
            // Rows the search matches take the accent colour; the rest keep the label colour.
            let label_colour = if search_hit(row, &needle) {
                Vec4f::from_u32(0x55d9cbff)
            } else {
                Vec4f::from_u32(0xd8e3e8ff)
            };
            label.set_text_color(cx, label_colour);
            let kind = item.label(cx, ids!(node_kind));
            kind.set_text(cx, row.kind);
            kind.set_text_color(cx, value_kind_colour(row.kind));
            item.label(cx, ids!(node_preview))
                .set_text(cx, &row.preview);
            let selected = row.path == self.selected_path;
            let hovered = self.hover == Some(index) || self.pressed == Some(index);
            let mut head = item.view(cx, ids!(row_head));
            if selected {
                script_apply_eval!(cx, head, { draw_bg +: { color: #173746 } });
            } else if hovered {
                script_apply_eval!(cx, head, { draw_bg +: { color: #112b38 } });
            } else {
                script_apply_eval!(cx, head, { draw_bg +: { color: #00000000 } });
            }
            item.draw_all_unscoped(cx);
        }
    }
}

impl MatchEvent for InvestigationPanel {
    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        self.handle_action_events(cx, actions);
    }
}

impl Widget for InvestigationPanel {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                self.draw_rows(cx, &mut list);
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        self.match_event(cx, event);
        if matches!(event, Event::Signal) {
            self.poll(cx);
        }
    }
}

/// Expands the ancestors of the difference at `path` and returns the search
/// and selected path to show. An active search that hides that row is cleared,
/// so the difference stays selected.
/// Text colour of a value's kind in the structure tree: one quiet hue per kind, so the
/// column reads as type badges. Kinds not listed here (for example `string`) take the
/// blue used for plain text.
fn value_kind_colour(kind: &str) -> Vec4f {
    Vec4f::from_u32(match kind {
        "object" => 0x55d9cbff,
        "array" => 0x7bd88fff,
        "number" => 0xf0b429ff,
        "boolean" => 0xc792eaff,
        "null" => 0x7d8696ff,
        _ => 0x9acaffff,
    })
}

/// Added, removed and changed counts of a comparison, in that order.
fn difference_counts(differences: &[FieldDiff]) -> [usize; 3] {
    let count = |kind: DiffKind| differences.iter().filter(|diff| diff.kind == kind).count();
    [
        count(DiffKind::Added),
        count(DiffKind::Removed),
        count(DiffKind::Changed),
    ]
}

/// Whether a visible row matches the search, in the same fields the tree searches.
fn search_hit(row: &VisibleNode, needle: &str) -> bool {
    !needle.is_empty()
        && [
            row.label.as_str(),
            row.path.as_str(),
            row.preview.as_str(),
            row.kind,
        ]
        .iter()
        .any(|field| field.to_lowercase().contains(needle))
}

fn reveal_difference(
    record: Option<&InvestigationRecord>,
    search: &str,
    expanded: &mut BTreeSet<String>,
    path: &str,
) -> (String, String) {
    let mut offset = 1;
    while let Some(pos) = path.get(offset..).and_then(|tail| tail.find('/')) {
        offset = offset.saturating_add(pos).saturating_add(1);
        if let Some(prefix) = path.get(..offset.saturating_sub(1)) {
            expanded.insert(prefix.to_owned());
        }
    }
    let hidden = !search.trim().is_empty()
        && record.is_some_and(|record| {
            !record
                .visible_nodes(search, expanded)
                .iter()
                .any(|row| row.path == path)
        });
    let search = if hidden {
        String::new()
    } else {
        search.to_owned()
    };
    (search, path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::investigate::fields::FieldLabels;
    use inventory_core::record::{Key, Value};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn record() -> InvestigationRecord {
        InvestigationRecord {
            account: "account".to_owned(),
            region: "region".to_owned(),
            kind: "kind".to_owned(),
            id: "id".to_owned(),
            name: None,
            content_hash: String::new(),
            record_bytes: 0,
            first_seen_ms: 0,
            last_changed_ms: 0,
            value: Some(Value::Map(BTreeMap::from([
                (Key::Name("count".to_owned()), Value::Int(3)),
                (Key::Name("gone".to_owned()), Value::Bool(true)),
            ]))),
            fields: FieldLabels::Unavailable(Arc::from("test catalog")),
        }
    }

    fn gone_path(record: &InvestigationRecord) -> TestResult<String> {
        let expanded = BTreeSet::from(["$".to_owned()]);
        record
            .visible_nodes("", &expanded)
            .iter()
            .find(|row| row.path.ends_with("gone"))
            .map(|row| row.path.clone())
            .ok_or_else(|| "the record has no gone row".into())
    }

    #[test]
    fn given_an_active_search_when_a_hidden_difference_is_selected_then_the_search_is_cleared_and_the_difference_stays_selected()
    -> TestResult {
        let record = record();
        let path = gone_path(&record)?;
        let mut expanded = BTreeSet::new();
        let (search, selected) = reveal_difference(Some(&record), "count", &mut expanded, &path);
        assert_eq!(search, "");
        assert_eq!(selected, path);
        assert!(
            record
                .visible_nodes(&search, &expanded)
                .iter()
                .any(|row| row.path == selected)
        );
        Ok(())
    }

    #[test]
    fn given_a_visible_difference_when_selected_then_the_search_is_left_alone() -> TestResult {
        let record = record();
        let path = gone_path(&record)?;
        let mut expanded = BTreeSet::new();
        let (search, selected) = reveal_difference(Some(&record), "gone", &mut expanded, &path);
        assert_eq!(search, "gone");
        assert_eq!(selected, path);
        Ok(())
    }
}
