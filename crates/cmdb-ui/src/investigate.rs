mod fields;
mod presentation;
mod tree;
mod worker;

use crate::portable::PortableConfig;
use inventory_read::model::GraphNode;
use makepad_widgets::{
    Actions, Apply, Area, ButtonWidgetExt, ButtonWidgetRefExt, Cx, Cx2d, DVec2, DrawStep,
    DrawStepApi, Event, LabelRef, LabelWidgetExt, LabelWidgetRefExt, LiveId, MatchEvent,
    PortalList, PortalListWidgetExt, PortalListWidgetRefExt, Scope, Script, ScriptApply,
    ScriptDeriveMarker, ScriptHook, ScriptMod, ScriptNew, ScriptObject, ScriptTypeId,
    ScriptTypeProps, ScriptValue, ScriptVm, ScriptVmCx, SignalToUI, TextInputWidgetExt, Vec2d,
    View, ViewWidgetExt, ViewWidgetRefExt, Walk, Widget, WidgetNode, WidgetRef, WidgetRegister,
    WidgetUid, id, ids, live_id, register_widget, script_apply_eval, script_proto_build_c,
    script_proto_inner, script_type_check_c,
};
use presentation::{format_utc, identity_string, same_identity, state_message};
use std::collections::BTreeSet;
pub use tree::InvestigationRecord;
use tree::{DiffKind, FieldDiff, MAX_DETAIL_TEXT_BYTES, VisibleNode, compare_values};
use worker::{InvestigationReader, ReaderEvent, RequestData};

const TREE_INDENT_STEP: f64 = 18.0;
const TREE_MAX_INDENT_LEVELS: usize = 8;
const TREE_NAME_COLUMN: f64 = 242.0;
const COMPARISON_INCOMPLETE_MESSAGE: &str =
    "Comparison incomplete · field walk exceeded the path count or path size limit";

mod ui;
pub use ui::script_mod;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatusRole {
    Success,
    Info,
    Warning,
    Danger,
}

const fn status_role(state: PanelState) -> StatusRole {
    match state {
        PanelState::Ready => StatusRole::Success,
        PanelState::Empty | PanelState::Loading => StatusRole::Info,
        PanelState::Oversized => StatusRole::Warning,
        PanelState::Missing | PanelState::Failed => StatusRole::Danger,
    }
}

const fn comparison_band_visible(pinned: bool) -> bool {
    pinned
}

fn can_trace(pinned: Option<&InvestigationRecord>, current: Option<&InvestigationRecord>) -> bool {
    pinned.zip(current).is_some_and(|(pin, current)| {
        !same_identity(pin, current) && pin.value.is_some() && current.value.is_some()
    })
}

fn pin_candidate(record: Option<&InvestigationRecord>) -> Option<&InvestigationRecord> {
    record.filter(|record| record.value.is_some())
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
    #[rust]
    expanded: BTreeSet<String>,
    #[rust]
    selected_path: String,
    #[rust]
    rows: Vec<VisibleNode>,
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

fn loaded_status(state: PanelState, record: &InvestigationRecord) -> &'static str {
    match (state, record.fields.unavailable_reason()) {
        (PanelState::Ready, None) => "Record ready",
        (PanelState::Ready, Some(_)) => "Record ready · field IDs only",
        _ => "Metadata ready · value too large",
    }
}

fn should_reload_resource(
    current: &Option<GraphNode>,
    next: &Option<GraphNode>,
    stale: bool,
) -> bool {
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

    pub const fn mark_stale(&mut self) {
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

    fn set_loaded_state(&mut self, has_value: bool) {
        if has_value {
            self.state = PanelState::Ready;
            self.expanded.insert(String::from("$"));
            self.selected_path = String::from("$");
        } else {
            self.state = PanelState::Oversized;
        }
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
            self.apply_event(cx, event);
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

    fn apply_event(&mut self, cx: &mut Cx, event: ReaderEvent) {
        match event {
            ReaderEvent::Cleared { .. } => {
                self.state = PanelState::Empty;
                self.record = None;
            }
            ReaderEvent::Loaded { record, .. } => {
                self.set_loaded_state(record.value.is_some());
                let status = loaded_status(self.state, &record);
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

    #[must_use]
    pub const fn current_record(&self) -> Option<&InvestigationRecord> {
        self.record.as_ref()
    }

    #[must_use]
    pub const fn pinned_record(&self) -> Option<&InvestigationRecord> {
        self.pinned_record.as_ref()
    }

    pub fn set_baseline_delta(&mut self, cx: &mut Cx, delta: &str) {
        if self.baseline_delta_text == delta {
            return;
        }
        self.baseline_delta_text = delta.to_owned();
        self.show_baseline_delta(cx);
    }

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

    fn set_search(&mut self, text: String) {
        self.search = text;
    }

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
        self.rows = self.record.as_ref().map_or_else(Vec::new, |record| {
            record.visible_nodes(&self.search, &self.expanded)
        });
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
        self.view.button(cx, ids!(trace_comparison)).set_enabled(
            cx,
            can_trace(self.pinned_record.as_ref(), self.record.as_ref()),
        );
        self.sync_record_header(cx);
        self.sync_record_facts(cx);
        self.sync_comparison_visibility(cx);
        self.sync_comparison_summary(cx);
        self.sync_difference_labels(cx);
        self.sync_selection_labels(cx);
    }

    fn sync_record_header(&mut self, cx: &mut Cx) {
        let view = &self.view;
        let title = match &self.record {
            Some(record) => match record.name.as_deref() {
                Some(name) => name,
                None => &record.id,
            },
            None => match self.state {
                PanelState::Loading => "Loading resource…",
                PanelState::Missing => "Resource record not found",
                PanelState::Failed => "Record unavailable",
                PanelState::Empty | PanelState::Ready | PanelState::Oversized => {
                    "Select a resource"
                }
            },
        };
        view.label(cx, ids!(record_title)).set_text(cx, title);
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
    }

    fn sync_record_facts(&mut self, cx: &mut Cx) {
        let view = &self.view;
        let details = self.record.as_ref().map(|record| {
            let mut notes = Vec::new();
            if record.value.is_none() {
                notes.push(String::from("Value detail limited to 256 KiB"));
            }
            if let Some(reason) = record.fields.unavailable_reason() {
                notes.push(format!("Field names unavailable: {reason}"));
            }
            notes.join("  ·  ")
        });
        let notes = match details.as_deref() {
            Some(message) => message,
            None => &self.error,
        };
        let facts = view.label(cx, ids!(record_facts));
        facts.set_visible(cx, !notes.is_empty());
        facts.set_text(cx, notes);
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
    }

    fn sync_comparison_visibility(&mut self, cx: &mut Cx) {
        let view = &self.view;
        let pinned = self.pinned_record.as_ref();
        let current = self.record.as_ref();
        if let Some(pin) = pinned {
            let identity_now = current.map(identity_string);
            let now = match identity_now.as_deref() {
                Some(now) => now,
                None => state_message(self.state, &self.error),
            };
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
        let comparison_visible = comparison_band_visible(pinned_any);
        for id in [
            ids!(comparison_identity),
            ids!(comparison_summary),
            ids!(clear_comparison),
            ids!(trace_comparison),
        ] {
            view.widget(cx, id).set_visible(cx, comparison_visible);
        }
        for id in [
            ids!(diff_position),
            ids!(comparison_values),
            ids!(diff_previous),
            ids!(diff_next),
        ] {
            view.widget(cx, id).set_visible(cx, differing);
        }
    }

    fn sync_comparison_summary(&mut self, cx: &mut Cx) {
        let view = &self.view;
        let pinned = self.pinned_record.as_ref();
        let current = self.record.as_ref();
        let comparison: String = match (pinned, current) {
            (None, _) => "Pin a resource to compare".into(),
            (Some(_), None) => format!(
                "Current observation unavailable: {}",
                state_message(self.state, &self.error)
            ),
            (Some(pin), Some(now)) if same_identity(pin, now) => {
                "Same resource selected · choose another in Inventory".into()
            }
            (Some(pin), Some(_)) if pin.value.is_none() => {
                "Pinned record value exceeds the 256 KiB comparison limit".into()
            }
            (Some(_), Some(now)) if now.value.is_none() => {
                "Current record value exceeds the 256 KiB comparison limit".into()
            }
            (Some(_), Some(_)) if !self.comparison_complete => COMPARISON_INCOMPLETE_MESSAGE.into(),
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
                    "No field differences · 0 added · 0 removed · 0 changed".into()
                } else {
                    format!(
                        "Field differences · {added} added · {removed} removed · {changed} changed"
                    )
                }
            }
        };
        view.label(cx, ids!(comparison_summary))
            .set_text(cx, &comparison);
    }

    fn sync_difference_labels(&mut self, cx: &mut Cx) {
        let view = &self.view;
        let pinned = self.pinned_record.as_ref();
        let current = self.record.as_ref();
        let difference = self.differences.get(self.difference_index);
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
            let display_path = current
                .or(pinned)
                .map(|record| record.display_path(&diff.path));
            let display = match display_path.as_deref() {
                Some(path) => path,
                None => &diff.path,
            };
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
    }

    fn sync_selection_labels(&mut self, cx: &mut Cx) {
        let view = &self.view;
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
            let Some(mut text) = formatted else {
                view.label(cx, ids!(selected_value)).set_text(cx, "");
                return;
            };
            if text.len() > MAX_DETAIL_TEXT_BYTES {
                text.truncate(text.floor_char_boundary(MAX_DETAIL_TEXT_BYTES));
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

    fn handle_search_actions(&mut self, cx: &mut Cx, actions: &Actions) {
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
    }

    fn handle_action_events(&mut self, cx: &mut Cx, actions: &Actions) {
        self.handle_search_actions(cx, actions);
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
            if let Some(record) = pin_candidate(self.record.as_ref()) {
                self.pinned_record = Some(record.clone());
                self.refresh_comparison();
                self.sync_labels(cx);
                self.view.redraw(cx);
            } else {
                self.set_record_status(
                    cx,
                    "This record is too large to pin; the detail limit is 256 KiB",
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
            if let Some(action) = self.track_tree_row(cx, actions, &item, index) {
                clicked = Some(action);
            }
        }
        let Some((index, toggle)) = clicked else {
            if (self.hover, self.pressed) != row_state {
                self.view.redraw(cx);
            }
            return;
        };
        if !self.select_tree_row(index, toggle) {
            return;
        }
        self.rebuild_rows();
        self.sync_labels(cx);
        self.view.redraw(cx);
    }

    fn track_tree_row(
        &mut self,
        cx: &mut Cx,
        actions: &Actions,
        item: &makepad_widgets::WidgetRef,
        index: usize,
    ) -> Option<(usize, bool)> {
        let clicked = item
            .button(cx, ids!(expand))
            .clicked(actions)
            .then_some((index, true));
        let head = item.view(cx, ids!(row_head));
        if head.finger_hover_in(actions).is_some() && self.hover != Some(index) {
            self.hover = Some(index);
        }
        if head.finger_hover_out(actions).is_some() && self.hover == Some(index) {
            self.hover = None;
        }
        if head
            .finger_down(actions)
            .is_some_and(|down| down.device.is_primary_hit())
        {
            self.pressed = Some(index);
        }
        let Some(up) = head.finger_up(actions) else {
            return clicked;
        };
        let hit = up.is_over && up.device.is_primary_hit() && self.pressed == Some(index);
        self.pressed = None;
        hit.then_some((index, false)).or(clicked)
    }

    fn select_tree_row(&mut self, index: usize, toggle: bool) -> bool {
        let Some(row) = self.rows.get(index).filter(|row| !row.path.is_empty()) else {
            return false;
        };
        if toggle && row.expandable {
            if !self.expanded.insert(row.path.clone()) {
                self.expanded.remove(&row.path);
            }
        } else {
            self.selected_path.clone_from(&row.path);
        }
        true
    }

    fn draw_empty_tree(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        list.set_item_range(cx, 0, 1);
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
    }

    fn draw_rows(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        if self.rows.is_empty() {
            self.draw_empty_tree(cx, list);
            return;
        }
        list.set_item_range(cx, 0, self.rows.len());
        while let Some(index) = list.next_visible_item(cx) {
            let Some(row) = self.rows.get(index) else {
                continue;
            };
            let (item, existed) = list.item_with_existed(cx, index, id!(Row));
            let selected = row.path == self.selected_path;
            let hovered = self.hover == Some(index) || self.pressed == Some(index);
            let paint = row_paint(row, row.direct_search_hit, selected, hovered);
            if !existed || self.painted.get(index).copied().flatten() != Some(paint) {
                apply_row_paint(cx, &item, row.kind, &paint);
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
    kind: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeadTone {
    Selected,
    Hovered,
    Rest,
}

fn row_paint(row: &VisibleNode, search_hit: bool, selected: bool, hovered: bool) -> RowPaint {
    let (open, leaf) = match (row.expandable, row.expanded) {
        (false, _) => (0.0, 1.0),
        (true, expanded) => (if expanded { 1.0 } else { 0.0 }, 0.0),
    };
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

pub fn remember_slot<T: Copy>(slots: &mut Vec<Option<T>>, index: usize, value: T) {
    if slots.len() <= index {
        slots.resize(index.saturating_add(1), None);
    }
    if let Some(slot) = slots.get_mut(index) {
        *slot = Some(value);
    }
}

fn apply_row_paint(cx: &mut Cx, item: &WidgetRef, kind: &str, paint: &RowPaint) {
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

fn difference_counts(differences: &[FieldDiff]) -> [usize; 3] {
    let count = |kind: DiffKind| differences.iter().filter(|diff| diff.kind == kind).count();
    [
        count(DiffKind::Added),
        count(DiffKind::Removed),
        count(DiffKind::Changed),
    ]
}

fn style_value_kind(cx: &mut Cx, mut kind: LabelRef, value_kind: &str) {
    match value_kind {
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
        && record.is_some_and(|item_record| {
            !item_record
                .visible_nodes(search, expanded)
                .iter()
                .any(|row| row.path == path)
        });
    let inner_search = if hidden {
        String::new()
    } else {
        search.to_owned()
    };
    (inner_search, path.to_owned())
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
            direct_search_hit: false,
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

    #[test]
    fn given_no_pinned_resource_when_the_comparison_band_is_decided_then_it_stays_hidden() {
        assert!(!comparison_band_visible(false));
        assert!(comparison_band_visible(true));
    }
    use inventory_core::record::{Key, Value};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    #[test]
    fn comparison_incomplete_message_covers_path_count_and_size_limits() {
        let path_budget = Value::Map(BTreeMap::from([(
            Key::Name("n".repeat(60 * 1024)),
            Value::List(vec![Value::Null; 40]),
        )]));
        let count_budget = Value::List(vec![Value::Null; 10_000]);
        for value in [path_budget, count_budget] {
            let result = compare_values(&value, &value);
            assert!(!result.complete);
            assert!(result.differences.is_empty());
        }
        assert_eq!(
            COMPARISON_INCOMPLETE_MESSAGE,
            "Comparison incomplete · field walk exceeded the path count or path size limit"
        );
    }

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

    fn oversized_record() -> InvestigationRecord {
        let mut record = record();
        record.value = None;
        record
    }

    fn other_record() -> InvestigationRecord {
        let mut record = record();
        record.id = "other".to_owned();
        record
    }

    #[test]
    fn given_an_oversized_state_when_the_state_message_is_shown_then_it_states_the_detail_limit_without_a_hash_claim_or_pin_instruction()
    {
        let message = state_message(PanelState::Oversized, "boom");
        assert_eq!(
            message,
            "Identity, lifecycle and size are available; record value exceeds the 256 KiB detail limit."
        );
        assert!(message.contains("256 KiB detail limit"));
        assert!(!message.to_lowercase().contains("hash"));
        assert!(!message.to_lowercase().contains("pin"));
        assert_eq!(status_role(PanelState::Oversized), StatusRole::Warning);
    }

    #[test]
    fn given_an_oversized_record_when_pin_comparison_is_pressed_then_the_pin_is_rejected_with_the_detail_limit_message()
    {
        let oversized = oversized_record();
        assert!(pin_candidate(Some(&oversized)).is_none());
        assert!(pin_candidate(Some(&record())).is_some());
        assert!(pin_candidate(None).is_none());
    }

    #[test]
    fn given_a_pinned_record_and_an_oversized_current_record_when_can_trace_is_decided_then_trace_is_disabled()
    {
        let pinned = record();
        let oversized = oversized_record();
        assert!(!can_trace(Some(&pinned), Some(&oversized)));
        assert!(can_trace(Some(&pinned), Some(&other_record())));
        assert!(!can_trace(Some(&pinned), Some(&pinned.clone())));
        assert!(!can_trace(None, Some(&record())));
        assert!(!can_trace(Some(&pinned), None));
    }
}
