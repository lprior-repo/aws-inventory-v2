mod fields;
mod presentation;
mod tree;
mod worker;

use crate::portable::PortableConfig;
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
/// The tone of the record status line: a ready state, a pending one, a limit that still
/// leaves the record usable, or a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatusRole {
    Success,
    Info,
    Warning,
    Danger,
}

/// The tone of the record status line for a panel state.
fn status_role(state: PanelState) -> StatusRole {
    match state {
        PanelState::Ready => StatusRole::Success,
        PanelState::Empty | PanelState::Loading => StatusRole::Info,
        PanelState::Oversized => StatusRole::Warning,
        PanelState::Missing | PanelState::Failed => StatusRole::Danger,
    }
}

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
    portable: Option<PortableConfig>,
    #[rust]
    node: Option<GraphNode>,
    /// Set when an accepted data revision arrives; the next resource update re-reads the record
    /// even when its identity is unchanged, so a stale or failed read cannot persist.
    #[rust]
    stale: bool,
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
    /// `search` trimmed and lowercased, kept current by `set_search` for the tree's hit test.
    #[rust]
    search_needle: String,
    #[rust]
    expanded: BTreeSet<String>,
    #[rust]
    selected_path: String,
    #[rust]
    rows: Vec<VisibleNode>,
    /// What each row slot last painted. A row widget that is kept between draws skips its
    /// script evaluations while its paint is unchanged.
    #[rust]
    painted: Vec<Option<RowPaint>>,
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

fn should_reload_resource(current: &Option<GraphNode>, next: &Option<GraphNode>, stale: bool) -> bool {
    stale || current != next
}

impl InvestigationPanel {
    pub fn set_source(
        &mut self,
        cx: &mut Cx,
        url: Option<&str>,
        portable: Option<&PortableConfig>,
    ) {
        let next = url.map(str::to_owned);
        let next_portable = portable.cloned();
        if self.database_url == next && self.portable == next_portable {
            return;
        }
        self.database_url = next;
        self.portable = next_portable;
        self.pinned_record = None;
        self.differences.clear();
        self.difference_index = 0;
        self.comparison_complete = false;
        self.reload(cx);
    }

    pub fn clear_record(&mut self, cx: &mut Cx) {
        self.node = None;
        self.pinned_record = None;
        self.reload(cx);
    }

    pub fn mark_stale(&mut self) {
        self.stale = true;
    }

    pub fn set_resource(&mut self, cx: &mut Cx, node: Option<GraphNode>) {
        if !should_reload_resource(&self.node, &node, self.stale) {
            return;
        }
        self.node = node;
        self.baseline_delta_text = "No baseline".to_owned();
        self.show_baseline_delta(cx);
        self.reload(cx);
    }

    pub fn reload(&mut self, cx: &mut Cx) {
        self.generation = self.generation.wrapping_add(1);
        self.stale = false;
        self.record = None;
        self.differences.clear();
        self.difference_index = 0;
        self.comparison_complete = false;
        self.rows.clear();
        self.expanded.clear();
        self.selected_path = "$".to_owned();
        self.error.clear();
        self.set_search(String::new());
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
                    self.set_record_status(cx, status, status_role(self.state));
                    self.refresh_comparison();
                    self.rebuild_rows();
                }
                ReaderEvent::Missing { .. } => {
                    self.state = PanelState::Missing;
                    self.record = None;
                    self.rows.clear();
                    self.set_record_status(cx, "Record not found", status_role(self.state));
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
        self.show_baseline_delta(cx);
    }

    /// Writes the baseline line and collapses it while it is empty, so no blank band is left
    /// in the header when there is no comparison.
    fn show_baseline_delta(&self, cx: &mut Cx) {
        let label = self.view.label(cx, ids!(baseline_delta));
        label.set_text(cx, &self.baseline_delta_text);
        label.set_visible(cx, !self.baseline_delta_text.is_empty());
    }

    fn read_failed(&mut self, cx: &mut Cx, error: String) {
        if self.node.is_none() {
            return;
        }
        self.state = PanelState::Failed;
        self.error = error;
        self.record = None;
        self.rows.clear();
        self.set_record_status(cx, "Record unavailable", status_role(self.state));
    }

    /// Keeps the search text and its trimmed, lowercased form together.
    fn set_search(&mut self, text: String) {
        self.search_needle = text.trim().to_lowercase();
        self.search = text;
    }

    /// Sets the record status message in its role's token, and shows the pill only while
    /// there is text.
    fn set_record_status(&self, cx: &mut Cx, text: &str, role: StatusRole) {
        let mut label = self.view.label(cx, ids!(record_action_status));
        label.set_text(cx, text);
        let mut pill = self.view.view(cx, ids!(record_status_pill));
        match role {
            StatusRole::Success => {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.success } });
                script_apply_eval!(cx, pill, { draw_bg +: { border_color: mod.tokens.success } });
            }
            StatusRole::Info => {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.info } });
                script_apply_eval!(cx, pill, { draw_bg +: { border_color: mod.tokens.info } });
            }
            StatusRole::Warning => {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.warning } });
                script_apply_eval!(cx, pill, { draw_bg +: { border_color: mod.tokens.warning } });
            }
            StatusRole::Danger => {
                script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.danger } });
                script_apply_eval!(cx, pill, { draw_bg +: { border_color: mod.tokens.danger } });
            }
        }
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
                portable: self.portable.clone(),
                node: self.node.clone(),
            }));
        }
        if self.node.is_some() && (self.database_url.is_some() || self.portable.is_some()) {
            self.state = PanelState::Loading;
            self.set_record_status(cx, "Loading…", status_role(self.state));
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
        self.set_search(search);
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
        let facts = view.label(cx, ids!(record_facts));
        facts.set_visible(cx, !notes.is_empty());
        facts.set_text(cx, &notes);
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
            self.set_search(text);
            self.rebuild_rows();
            self.sync_labels(cx);
            self.view.redraw(cx);
        }
        if self.view.button(cx, ids!(clear_search)).clicked(actions) {
            self.set_search(String::new());
            self.view
                .text_input(cx, ids!(record_search))
                .set_text(cx, "");
            self.rebuild_rows();
            self.sync_labels(cx);
            self.view.redraw(cx);
        }
        if self.view.button(cx, ids!(copy_value)).clicked(actions) {
            let (message, role) = if self.copy_selected_value(cx) {
                ("Field copied", StatusRole::Success)
            } else {
                ("Value unavailable or too large", StatusRole::Danger)
            };
            self.set_record_status(cx, message, role);
        }
        if self.view.button(cx, ids!(copy_record)).clicked(actions) {
            let (message, role) = if self.copy_full_record(cx) {
                ("Record copied", StatusRole::Success)
            } else {
                (
                    "Record exceeds the 2 MiB JSON copy limit",
                    StatusRole::Danger,
                )
            };
            self.set_record_status(cx, message, role);
        }
        if self.view.button(cx, ids!(pin_comparison)).clicked(actions) {
            if let Some(record) = self.record.as_ref().filter(|record| record.value.is_some()) {
                self.pinned_record = Some(record.clone());
                self.refresh_comparison();
                self.sync_labels(cx);
                self.view.redraw(cx);
            } else {
                self.set_record_status(
                    cx,
                    "Load a record value before pinning",
                    StatusRole::Warning,
                );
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

    fn draw_rows(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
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
        let needle = self.search_needle.as_str();
        while let Some(index) = list.next_visible_item(cx) {
            let Some(row) = self.rows.get(index) else {
                continue;
            };
            let (item, existed) = list.item_with_existed(cx, index, id!(Row));
            let selected = row.path == self.selected_path;
            let hovered = self.hover == Some(index) || self.pressed == Some(index);
            let paint = row_paint(row, search_hit(row, needle), selected, hovered);
            // A recycled or new row widget starts from the template, so it is always painted.
            // A kept widget already shows what this slot painted last, so it is skipped.
            if !existed || self.painted.get(index).copied().flatten() != Some(paint) {
                apply_row_paint(cx, &item, row.kind, paint);
                remember_slot(&mut self.painted, index, paint);
            }
            item.label(cx, ids!(node_label)).set_text(cx, &row.label);
            item.label(cx, ids!(node_kind)).set_text(cx, row.kind);
            item.label(cx, ids!(node_preview))
                .set_text(cx, &row.preview);
            item.draw_all_unscoped(cx);
        }
    }
}

/// Everything a tree row paints through script evaluations, so a row whose values are
/// unchanged skips them. Built from the row and its state on each draw.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RowPaint {
    open: f64,
    leaf: f64,
    indent: f64,
    rails: f64,
    last: f64,
    label_width: f64,
    search_hit: bool,
    head: HeadTone,
    /// The value kind, which colours the kind caption; a slot reused for another value repaints.
    kind: &'static str,
}

/// The row's head fill: the selected row, the hovered or pressed row, or the resting face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeadTone {
    Selected,
    Hovered,
    Rest,
}

/// The paint values for one visible row.
fn row_paint(row: &VisibleNode, search_hit: bool, selected: bool, hovered: bool) -> RowPaint {
    let (open, leaf) = match (row.expandable, row.expanded) {
        (false, _) => (0.0, 1.0),
        (true, expanded) => (if expanded { 1.0 } else { 0.0 }, 0.0),
    };
    // Deep paths keep a bounded indent so the label column stays readable.
    let levels = u16::try_from(row.depth.min(TREE_MAX_INDENT_LEVELS)).unwrap_or(0);
    let indent = f64::from(levels) * TREE_INDENT_STEP;
    let head = if selected {
        HeadTone::Selected
    } else if hovered {
        HeadTone::Hovered
    } else {
        HeadTone::Rest
    };
    RowPaint {
        open,
        leaf,
        indent,
        rails: f64::from(row.rails),
        last: if row.last_sibling { 1.0 } else { 0.0 },
        label_width: TREE_NAME_COLUMN - indent,
        search_hit,
        head,
        kind: row.kind,
    }
}

/// Stores `value` for list slot `index`, growing the record when the slot is new. A list
/// keeps a row widget between draws, so a slot's record says what that widget shows.
pub fn remember_slot<T: Copy>(slots: &mut Vec<Option<T>>, index: usize, value: T) {
    if slots.len() <= index {
        slots.resize(index.saturating_add(1), None);
    }
    if let Some(slot) = slots.get_mut(index) {
        *slot = Some(value);
    }
}

/// Applies `paint` and the row's kind colour to one tree row widget.
fn apply_row_paint(cx: &mut Cx, item: &WidgetRef, kind: &str, paint: RowPaint) {
    let open = paint.open;
    let leaf = paint.leaf;
    let mut expand = item.button(cx, ids!(expand));
    script_apply_eval!(cx, expand, { draw_bg +: { open: #(open) leaf: #(leaf) } });
    let indent = paint.indent;
    let rails = paint.rails;
    let last = paint.last;
    let mut tree_indent = item.view(cx, ids!(tree_indent));
    script_apply_eval!(cx, tree_indent, {
        width: #(indent)
        draw_bg +: { rails: #(rails) last: #(last) }
    });
    let label_width = paint.label_width;
    let mut label = item.label(cx, ids!(node_label));
    script_apply_eval!(cx, label, { width: #(label_width) });
    // Rows the search matches take the accent colour; the rest keep the label colour.
    if paint.search_hit {
        script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.accent } });
    } else {
        script_apply_eval!(cx, label, { draw_text +: { color: mod.tokens.text_bright } });
    }
    style_value_kind(cx, item.label(cx, ids!(node_kind)), kind);
    let mut head = item.view(cx, ids!(row_head));
    match paint.head {
        HeadTone::Selected => {
            script_apply_eval!(cx, head, { draw_bg +: { color: #173746 } });
        }
        HeadTone::Hovered => {
            script_apply_eval!(cx, head, { draw_bg +: { color: #112b38 } });
        }
        HeadTone::Rest => {
            script_apply_eval!(cx, head, { draw_bg +: { color: mod.tokens.transparent } });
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

/// Added, removed and changed counts of a comparison, in that order.
fn difference_counts(differences: &[FieldDiff]) -> [usize; 3] {
    let count = |kind: DiffKind| differences.iter().filter(|diff| diff.kind == kind).count();
    [
        count(DiffKind::Added),
        count(DiffKind::Removed),
        count(DiffKind::Changed),
    ]
}

/// Paints a value's kind in the structure tree: one quiet app token per kind, so the column
/// reads as type badges. Kinds not listed (for example `string`) take the info token.
fn style_value_kind(cx: &mut Cx, mut kind: LabelRef, value_kind: &str) {
    match value_kind {
        // A tree limit (display or path bound) is a warning, not an ordinary kind.
        "limit" => {
            script_apply_eval!(cx, kind, { draw_text +: { color: mod.tokens.warning } });
        }
        "object" => {
            script_apply_eval!(cx, kind, { draw_text +: { color: mod.tokens.accent } });
        }
        "array" => {
            script_apply_eval!(cx, kind, { draw_text +: { color: mod.tokens.hue_5 } });
        }
        "number" => {
            script_apply_eval!(cx, kind, { draw_text +: { color: mod.tokens.hue_2 } });
        }
        "boolean" => {
            script_apply_eval!(cx, kind, { draw_text +: { color: mod.tokens.hue_3 } });
        }
        "null" => {
            script_apply_eval!(cx, kind, { draw_text +: { color: mod.tokens.hue_neutral } });
        }
        _ => {
            script_apply_eval!(cx, kind, { draw_text +: { color: mod.tokens.info } });
        }
    }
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

/// Expands the ancestors of the difference at `path` and returns the search
/// and selected path to show. An active search that hides that row is cleared,
/// so the difference stays selected.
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

    #[test]
    fn given_a_slot_reused_for_another_value_kind_when_painted_then_the_cache_key_differs() {
        let node = |kind: &'static str| VisibleNode {
            path: "$.a".to_owned(),
            label: "a".to_owned(),
            kind,
            preview: String::new(),
            depth: 1,
            expandable: false,
            expanded: false,
            last_sibling: true,
            rails: 0,
        };
        let text = row_paint(&node("string"), false, false, false);
        let number = row_paint(&node("number"), false, false, false);
        assert_ne!(text, number);
        assert_eq!(text, row_paint(&node("string"), false, false, false));
    }

    #[test]
    fn given_a_stale_panel_when_its_identity_is_unchanged_then_it_reloads() {
        let node = |id: &str| {
            Some(GraphNode {
                account: "account".to_owned(),
                region: "region".to_owned(),
                kind: "kind".to_owned(),
                id: id.to_owned(),
            })
        };
        let current = node("id");
        assert!(!should_reload_resource(&current, &current, false));
        assert!(should_reload_resource(&current, &current, true));
        assert!(should_reload_resource(&current, &node("new-id"), false));
        assert!(should_reload_resource(&None, &None, true));
    }

    #[test]
    fn given_a_panel_state_when_its_status_is_shown_then_the_role_follows_the_state() {
        assert_eq!(status_role(PanelState::Ready), StatusRole::Success);
        assert_eq!(status_role(PanelState::Loading), StatusRole::Info);
        assert_eq!(status_role(PanelState::Empty), StatusRole::Info);
        assert_eq!(status_role(PanelState::Oversized), StatusRole::Warning);
        assert_eq!(status_role(PanelState::Missing), StatusRole::Danger);
        assert_eq!(status_role(PanelState::Failed), StatusRole::Danger);
    }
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
