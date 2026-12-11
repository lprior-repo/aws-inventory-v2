mod fields;
mod tree;
mod worker;

use inventory_read::model::GraphNode;
use makepad_widgets::*;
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

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let InvestigationTreeRow = View{
        width: Fill height: 31
        flow: Down
        row_head := RoundedView{
            width: Fill height: 30
            flow: Right spacing: 0
            align: Align{y: 0.5}
            padding: Inset{left: 0 right: 8 top: 0 bottom: 0}
            draw_bg.color: #00000000
            // A View reports finger/hover actions only when it has a cursor;
            // without one, row selection and hover never fired.
            cursor: MouseCursor.Hand
            // Connectors are shapes, not box-drawing glyphs: the bundled UI
            // fonts lack them, so text connectors painted as tofu.
            tree_indent := SolidView{
                width: 0 height: Fill
                draw_bg +: {
                    // Bit `c` of `rails` keeps a guide in column `c`; `last` ends
                    // the row's own connector at its branch.
                    rails: instance(0.0)
                    last: instance(1.0)
                    // Hard-edged 1px lines: an antialiased 1px SDF rect painted
                    // at a fraction of its colour and the guides vanished.
                    pixel: fn() {
                        let p = self.pos * self.rect_size
                        let column = floor(p.x / 18.0)
                        let own = floor(self.rect_size.x / 18.0 + 0.5) - 1.0
                        let x = column * 18.0 + 8.0
                        let mid = floor(self.rect_size.y * 0.5)
                        let on_guide = p.x >= x && p.x < x + 1.0
                        if column >= own {
                            let stem_end = mix(self.rect_size.y, mid + 1.0, self.last)
                            let on_stem = on_guide && p.y < stem_end
                            let on_branch = p.x >= x && p.y >= mid && p.y < mid + 1.0
                            if on_stem || on_branch {
                                return #4b6f7d
                            }
                        } else {
                            let bit = fract(floor(self.rails / pow(2.0, column)) * 0.5)
                            if on_guide && bit > 0.25 {
                                return #2b4653
                            }
                        }
                        return vec4(0.0, 0.0, 0.0, 0.0)
                    }
                }
            }
            expand := ButtonFlatter{
                width: 18 height: 28
                margin: 0
                padding: 0
                text: ""
                draw_bg +: {
                    open: instance(0.0)
                    leaf: instance(0.0)
                    pixel: fn() {
                        let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                        let cx = self.rect_size.x * 0.5
                        let cy = self.rect_size.y * 0.5
                        if self.leaf > 0.5 {
                            sdf.circle(cx, cy, 1.75)
                            sdf.fill(#56717d)
                        } else {
                            let s = 3.5
                            if self.open > 0.5 {
                                sdf.move_to(cx - s, cy - s * 0.5)
                                sdf.line_to(cx, cy + s * 0.5)
                                sdf.line_to(cx + s, cy - s * 0.5)
                            } else {
                                sdf.move_to(cx - s * 0.5, cy - s)
                                sdf.line_to(cx + s * 0.5, cy)
                                sdf.line_to(cx - s * 0.5, cy + s)
                            }
                            sdf.stroke(mix(#8fa9b5, #eaf5f5, self.hover), 1.5)
                        }
                        return sdf.result
                    }
                }
            }
            node_label := Label{
                width: 242 height: Fit
                margin: Inset{left: 4}
                max_lines: 1 text_overflow: Ellipsis
                text: ""
                draw_text.color: #d8e3e8
                draw_text.text_style: theme.font_body_s
            }
            node_kind := Label{
                width: 76 height: Fit
                max_lines: 1 text_overflow: Ellipsis
                text: ""
                draw_text.color: #75a5b2
                draw_text.text_style: theme.font_code
            }
            node_preview := Label{
                width: Fill height: Fit
                max_lines: 1 text_overflow: Ellipsis
                text: ""
                draw_text.color: #91a5ae
                draw_text.text_style: theme.font_code
            }
        }
        SolidView{width: Fill height: 1 draw_bg.color: #172b37}
    }

    mod.widgets.InvestigationPanelBase = #(InvestigationPanel::register_widget(vm))
    mod.widgets.InvestigationPanel = set_type_default() do mod.widgets.InvestigationPanelBase{
        width: Fill height: Fill
        flow: Down spacing: 0
        draw_bg.color: #071522
        View{
            width: Fill height: Fit
            flow: Right spacing: 20
            padding: Inset{left: 24 right: 24 top: 14 bottom: 14}
            align: Align{y: 0.0}
            draw_bg.color: #102330
            View{
                width: Fill height: Fit
                flow: Down spacing: 5
                Label{
                    height: Fit
                    text: "RESOURCE INVESTIGATION"
                    draw_text.color: #67d7c9
                    draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                }
                record_title := Label{
                    width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                    text: "Select a resource"
                    draw_text.color: #f2f7f7
                    draw_text.text_style: theme.font_title_m
                }
                record_identity := Label{
                    width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                    text: "Typed PostgreSQL record · nested maps and arrays"
                    draw_text.color: #91a5ae
                    draw_text.text_style: theme.font_body_s
                }
                baseline_delta := Label{
                    width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis
                    text: ""
                    draw_text.color: #67d7c9
                    draw_text.text_style: theme.font_body_s
                }
            }
            View{
                width: Fit height: Fit
                flow: Down spacing: 5
                record_lifecycle := Label{
                    width: 285 height: Fit max_lines: 2 text_overflow: Ellipsis
                    text: ""
                    draw_text.color: #b3c4ca
                    draw_text.text_style: theme.font_code
                }
                record_facts := Label{
                    width: 285 height: Fit max_lines: 2 text_overflow: Ellipsis
                    text: ""
                    draw_text.color: #78929f
                    draw_text.text_style: theme.font_body_s
                }
            }
            View{
                width: Fit height: Fit flow: Down spacing: 7
                copy_record := ButtonFlatter{
                    width: Fit height: 28 text: "Copy record"
                    padding: Inset{left: 11 right: 11 top: 0 bottom: 0}
                    draw_bg +: {color: #153343 color_hover: #1d4a59 color_down: #286271 border_radius: theme.radius_s}
                    draw_text +: {color: #d4e6e8 color_hover: #ffffff}
                }
                record_action_status := Label{
                    width: Fit height: Fit text: ""
                    draw_text.color: #67d7c9
                    draw_text.text_style: theme.font_body_s
                }
            }
        }
        SolidView{width: Fill height: 1 draw_bg.color: #244150}
        View{
            width: Fill height: Fit
            flow: Down spacing: 5
            padding: Inset{left: 24 right: 24 top: 8 bottom: 9}
            draw_bg.color: #0b1d29
            View{width: Fill height: Fit flow: Right spacing: 10 align: Align{y: 0.5}
                pin_comparison := ButtonFlatter{width: Fit height: 27 text: "Pin current" padding: Inset{left: 10 right: 10 top: 0 bottom: 0} draw_text +: {color: #67d7c9 color_hover: #ffffff}}
                clear_comparison := ButtonFlatter{visible: false width: Fit height: 27 text: "Clear pin" padding: Inset{left: 10 right: 10 top: 0 bottom: 0} draw_text +: {color: #8ba5af color_hover: #e9f3f4}}
                trace_comparison := ButtonFlatter{visible: false width: Fit height: 27 text: "Find path A → B" enabled: false padding: Inset{left: 9 right: 9 top: 0 bottom: 0} draw_text +: {color: #67d7c9 color_hover: #ffffff color_disabled: theme.color_text_meta}}
                View{width: Fill height: 1}
                diff_previous := ButtonFlatter{visible: false width: Fit height: 27 text: "‹" draw_text +: {color: #8ba5af color_hover: #ffffff}}
                diff_next := ButtonFlatter{visible: false width: Fit height: 27 text: "›" draw_text +: {color: #8ba5af color_hover: #ffffff}}
            }
            comparison_identity := Label{visible: false width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: #91a5ae draw_text.text_style: theme.font_body_s}
            comparison_summary := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "Pin a resource to compare" draw_text.color: #78909a draw_text.text_style: theme.font_body_s}
            diff_position := Label{visible: false width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: #67d7c9 draw_text.text_style: theme.font_code}
            comparison_values := View{visible: false width: Fill height: Fit flow: Right spacing: 12
                comparison_before := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: #c4d5da draw_text.text_style: theme.font_code}
                comparison_after := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: #c4d5da draw_text.text_style: theme.font_code}
            }
        }
        View{
            width: Fill height: 48
            flow: Right spacing: 12
            padding: Inset{left: 24 right: 24 top: 8 bottom: 8}
            align: Align{y: 0.5}
            record_search := TextInput{
                width: 300 height: 30
                empty_text: "Search field names, paths, values…"
                padding: Inset{left: 10 right: 10 top: 5 bottom: 0}
                draw_bg +: {
                    color: #0c1e2a color_hover: #102b3b color_focus: #0c1e2a
                    border_color: #203c49 border_color_hover: #315968
                    border_color_focus: #50c9bb border_radius: theme.radius_s
                }
                draw_text +: {color: #d9e5e8 color_empty: #78909a}
                draw_cursor +: {color: #57d6c7}
            }
            search_status := Label{
                width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                text: "Expand a map or array to browse its children"
                draw_text.color: #718b96
                draw_text.text_style: theme.font_body_s
            }
            clear_search := ButtonFlatter{
                width: Fit height: 26 text: "Clear"
                draw_text +: {color: #8ba5af color_hover: #e9f3f4}
            }
        }
        View{
            width: Fill height: Fill
            flow: Right spacing: 0
            SolidView{
                width: Fill height: Fill
                flow: Down spacing: 0
                draw_bg.color: #081824
                View{
                    width: Fill height: 36
                    flow: Right spacing: 8
                    padding: Inset{left: 19 right: 18 top: 0 bottom: 0}
                    align: Align{y: 0.5}
                    draw_bg.color: #0e202c
                    Label{text: "STRUCTURE" draw_text.color: #8ca4ad draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    tree_count := Label{width: Fill height: Fit text: "" draw_text.color: #587784 draw_text.text_style: theme.font_body_s}
                }
                tree_list := PortalList{
                    width: Fill height: Fill
                    padding: Inset{left: 14 right: 8 top: 6 bottom: 8}
                    scroll_bar: ScrollBar{}
                    spacing: 0
                    Row := CachedView{InvestigationTreeRow{}}
                    Empty := CachedView{View{
                        width: Fill height: 64
                        align: Align{x: 0.0 y: 0.5}
                        empty_tree := Label{
                            width: Fill height: Fit
                            text: "Choose a resource to inspect its record."
                            draw_text.color: #8ca4ad
                            draw_text.text_style: theme.font_body_s
                        }
                    }}
                }
            }
            SolidView{width: 1 height: Fill draw_bg.color: #203946}
            SolidView{
                width: 440 height: Fill
                flow: Down spacing: 0
                draw_bg.color: #0b1d29
                View{
                    width: Fill height: 36
                    flow: Right spacing: 8
                    padding: Inset{left: 20 right: 16 top: 0 bottom: 0}
                    align: Align{y: 0.5}
                    draw_bg.color: #0e202c
                    Label{text: "FIELD DETAIL" draw_text.color: #8ca4ad draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    copy_value := ButtonFlatter{
                        width: Fit height: 25 text: "Copy value"
                        padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                        draw_text +: {color: #67d7c9 color_hover: #ffffff}
                    }
                }
                ScrollYView{
                    width: Fill height: Fill
                    flow: Down spacing: 12
                    padding: Inset{left: 20 right: 18 top: 18 bottom: 20}
                    selected_path := Label{
                        width: Fill height: Fit
                        text: "$"
                        draw_text.color: #52d5c6
                        draw_text.text_style: theme.font_code
                    }
                    selected_type := Label{
                        width: Fill height: Fit
                        text: "Waiting for resource"
                        draw_text.color: #79939d
                        draw_text.text_style: theme.font_body_s
                    }
                    selected_value := Label{
                        width: Fill height: Fit
                        text: ""
                        draw_text.color: #d8e4e7
                        draw_text.text_style: theme.font_code
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PanelState {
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
                    self.view
                        .label(cx, ids!(record_action_status))
                        .set_text(cx, status);
                    self.refresh_comparison();
                    self.rebuild_rows();
                }
                ReaderEvent::Missing { .. } => {
                    self.state = PanelState::Missing;
                    self.record = None;
                    self.rows.clear();
                    self.view
                        .label(cx, ids!(record_action_status))
                        .set_text(cx, "Record not found");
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
        self.view
            .label(cx, ids!(record_action_status))
            .set_text(cx, "Record unavailable");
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
            self.view
                .label(cx, ids!(record_action_status))
                .set_text(cx, "Loading…");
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
        self.selected_path.clone_from(&path);
        let mut offset = 1;
        while let Some(pos) = path.get(offset..).and_then(|tail| tail.find('/')) {
            offset = offset.saturating_add(pos).saturating_add(1);
            if let Some(prefix) = path.get(..offset.saturating_sub(1)) {
                self.expanded.insert(prefix.to_owned());
            }
        }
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
        let identity = self.record.as_ref().map_or_else(
            || "Typed PostgreSQL record · nested maps and arrays".to_owned(),
            |record| {
                format!(
                    "{} · {} · {} · {}",
                    record.kind, record.account, record.region, record.id
                )
            },
        );
        view.label(cx, ids!(record_identity))
            .set_text(cx, &identity);
        let lifecycle = self.record.as_ref().map_or_else(String::new, |record| {
            format!(
                "FIRST SEEN  {}\nLAST CHANGE  {}",
                format_utc(record.first_seen_ms),
                format_utc(record.last_changed_ms)
            )
        });
        view.label(cx, ids!(record_lifecycle))
            .set_text(cx, &lifecycle);
        let facts = self.record.as_ref().map_or_else(
            || self.error.clone(),
            |record| {
                let facts = format!(
                    "{} bytes  ·  BLAKE3 {}",
                    record.record_bytes, record.content_hash
                );
                let facts = if record.value.is_none() {
                    format!("{facts}  ·  Value detail limited to 256 KiB")
                } else {
                    facts
                };
                match record.fields.unavailable_reason() {
                    Some(reason) => format!("{facts}  ·  Field names unavailable: {reason}"),
                    None => facts,
                }
            },
        );
        view.label(cx, ids!(record_facts)).set_text(cx, &facts);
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
            self.view
                .label(cx, ids!(record_action_status))
                .set_text(cx, message);
        }
        if self.view.button(cx, ids!(copy_record)).clicked(actions) {
            let message = if self.copy_full_record(cx) {
                "Record copied"
            } else {
                "Record exceeds the 2 MiB JSON copy limit"
            };
            self.view
                .label(cx, ids!(record_action_status))
                .set_text(cx, message);
        }
        if self.view.button(cx, ids!(pin_comparison)).clicked(actions) {
            if let Some(record) = self.record.as_ref().filter(|record| record.value.is_some()) {
                self.pinned_record = Some(record.clone());
                self.refresh_comparison();
                self.sync_labels(cx);
                self.view.redraw(cx);
            } else {
                self.view
                    .label(cx, ids!(record_action_status))
                    .set_text(cx, "Load a record value before pinning");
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
            item.label(cx, ids!(node_kind)).set_text(cx, row.kind);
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

fn state_message(state: PanelState, error: &str) -> &str {
    match state {
        PanelState::Empty => "Select a resource from the inventory or graph.",
        PanelState::Loading => "Loading the resource record from PostgreSQL…",
        PanelState::Ready => "",
        PanelState::Missing => "The resource no longer exists in the current snapshot.",
        PanelState::Oversized => {
            "Metadata and hash are available; record value exceeds the 256 KiB detail limit."
        }
        PanelState::Failed => error,
    }
}

fn identity_string(record: &InvestigationRecord) -> String {
    format!(
        "{} / {} / {} / {}",
        record.account, record.region, record.kind, record.id
    )
}

fn same_identity(left: &InvestigationRecord, right: &InvestigationRecord) -> bool {
    left.account == right.account
        && left.region == right.region
        && left.kind == right.kind
        && left.id == right.id
}

fn format_utc(milliseconds: i64) -> String {
    let nanos = i128::from(milliseconds).saturating_mul(1_000_000);
    time::OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()
        .and_then(|time| {
            time.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| format!("{milliseconds} ms"))
}
