pub(crate) mod badge;
mod csv;
mod facet_rank;
mod glide;
mod sort;
mod state;
mod widget;

pub(crate) use cmdb_ui::age::{ChangedWithin, now_ms, relative_age};
pub(crate) use csv::{copy_status, rows_to_csv};
pub(crate) use sort::{SortDir, SortKey, caret_pose, next_sort};

use facet_rank::FacetRank;

pub(crate) use badge::badge_colour;
use cmdb_ui::age::changed_positions;
pub(crate) use cmdb_ui::age::{AgeBucket, row_bucket};
use state::{
    DisplayChange, apply_filter_enqueue_result, apply_graph_data, apply_selection_enqueue_result,
    apply_snapshot_data, display_change,
};
use widget::{draw_empty, item_count, kind_pill_hugs};

use makepad_widgets::*;

use crate::dag::motion::{Fade, MAX_STEP};
use crate::dag::view::f32_of;
use crate::data::{Data, Filter, Row};
use crate::tips::{TipRequest, group_tip, label_is_cut_short};

/// The full name, id and kind of a row when the column cuts one of them short: each label's
/// laid-out text is measured against the width its column leaves it.
fn row_tip(cx: &mut Cx, item: &WidgetRef) -> Option<String> {
    let labels = [
        item.label(cx, ids!(name)),
        item.label(cx, ids!(res_id)),
        item.label(cx, ids!(kind)),
    ];
    let mut any_cut = false;
    for label in &labels {
        any_cut |= label_is_cut_short(cx, label);
    }
    let texts: Vec<String> = labels.iter().map(|label| label.text()).collect();
    let lines: Vec<&str> = texts.iter().map(String::as_str).collect();
    group_tip(any_cut, &lines)
}
use glide::{glide, place_bar};
use sort::sorted_order;

/// A keyboard move through the loaded rows, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectionStep {
    /// Forward (positive) or back (negative) by this many rows.
    By(isize),
    First,
    Last,
}

/// The display position that `step` lands on from `current`, clamped to the
/// `len` rows. `None` when nothing is loaded, the step is empty, or the
/// selection would not move.
pub(crate) fn step_position(
    current: Option<usize>,
    step: SelectionStep,
    len: usize,
) -> Option<usize> {
    let last = len.checked_sub(1)?;
    let target = match step {
        SelectionStep::First => 0,
        SelectionStep::Last => last,
        SelectionStep::By(0) => return None,
        SelectionStep::By(delta) => {
            let distance = delta.unsigned_abs();
            match current.map(|index| index.min(last)) {
                None if delta > 0 => 0,
                None => last,
                Some(index) if delta > 0 => index.saturating_add(distance).min(last),
                Some(index) => index.saturating_sub(distance),
            }
        }
    };
    (current != Some(target)).then_some(target)
}

/// Approach rate (1/s) of the hover sheen fade.
const HOVER_RATE: f64 = 12.0;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // Drawn over the rows: the selection bar and its faint tint, and the hover
    // sheen. Both are their own quads, so they move without touching the
    // cached row textures. Colours are the selection token in premultiplied
    // form.
    mod.draw.DrawTableBar = mod.std.set_type_default() do #(DrawTableBar::script_shader(vm)){
        ..mod.draw.DrawQuad
        pixel: fn(){
            let bar = clamp(3.0 - self.pos.x * self.rect_size.x, 0.0, 1.0)
            return Pal.premul(mix(vec4(0.259, 0.839, 0.769, 0.09), vec4(0.259, 0.839, 0.769, 1.0), bar))
        }
    }
    mod.draw.DrawTableSheen = mod.std.set_type_default() do #(DrawTableSheen::script_shader(vm)){
        ..mod.draw.DrawQuad
        pixel: fn(){
            let fade = clamp(1.0 - self.pos.x / 0.6, 0.0, 1.0)
            return Pal.premul(vec4(0.259, 0.839, 0.769, 0.10 * self.alpha * fade))
        }
    }

    // Name first, then the id only where it says something the name does
    // not, the readable kind, and the scope. The account column sits last and
    // hides while the inventory spans a single account.
    mod.widgets.cmdb_col_kind = 184
    mod.widgets.cmdb_col_region = 104
    mod.widgets.cmdb_col_account = 104

    let TableRow = View{
        width: Fill height: 37
        flow: Down spacing: 0
        row_head := RoundedView{
            width: Fill height: 36
            flow: Right spacing: 0
            align: Align{y: 0.5}
            draw_bg.color: theme.color_u_hidden
            // A View only reports finger/hover actions when it has a cursor; without
            // it row clicks and hover never reached `click_index`/`track_hover`.
            cursor: MouseCursor.Hand
            // A 3px gutter the table's selection bar is drawn over, so the cells
            // keep the header's columns whatever the row state.
            View{width: 3 height: 36}
            // The change-age dot sits in a fixed 14px slot so the name column keeps
            // its place under the header (3 gutter + 14 slot + 7 padding = 24).
            View{width: 14 height: 36 flow: Right spacing: 0 align: Align{y: 0.5}
                padding: Inset{left: 4 right: 0 top: 0 bottom: 0}
                age_dot := RoundedView{width: 6 height: 6
                    draw_bg.color: theme.color_u_hidden
                    draw_bg.border_radius: 3.0
                }
            }
            View{
                width: Fill height: Fill
                flow: Right spacing: 0
                align: Align{y: 0.5}
                padding: Inset{left: 7 right: 24 top: 0 bottom: 0}
                // Every cell is a Fill-width label inside a sized View: Makepad lays
                // out Fill-width and fixed-width labels with different line boxes, so
                // mixing them put the ID/NAME text 2px above ACCOUNT/REGION/KIND.
                View{width: Fill height: Fit padding: Inset{right: 16}
                    name := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                }
                View{width: Fill height: Fit padding: Inset{right: 16}
                    res_id := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                }
                View{width: mod.widgets.cmdb_col_kind height: Fit padding: Inset{right: 16}
                    // The pill's fill and border are set per row from the kind's badge hue.
                    // Hugs short kinds, fills the column and truncates long ones (see fill_row).
                    kind_pill := RoundedView{width: Fit height: Fit
                        padding: Inset{left: 8 right: 8 top: 2 bottom: 2}
                        draw_bg.color: theme.color_u_hidden
                        draw_bg.border_color: theme.color_u_hidden
                        draw_bg.border_size: 1.0
                        draw_bg.border_radius: 9
                        kind := Label{width: Fit height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: theme.color_text draw_text.text_style: theme.font_body_s}
                    }
                }
                View{width: mod.widgets.cmdb_col_region height: Fit
                    region := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                }
                account_cell := View{width: mod.widgets.cmdb_col_account height: Fit
                    account := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                }
            }
        }
        SolidView{width: Fill height: 1 draw_bg.color: theme.color_u_1}
    }

    // The single empty item (see table/widget.rs). While loading it shows only
    // the loading text; otherwise the empty block, led by a search glyph. The
    // built-in empty-state widget is in the catalog family, which this app does
    // not link, so the block is restyled here. Rust sets each block's top margin
    // so it sits centred in the table.
    let TableEmpty = View{
        width: Fill height: Fill
        flow: Down align: Align{x: 0.5 y: 0.0}
        loading_block := View{
            width: Fit height: Fit
            margin: Inset{top: 0 left: 0 right: 0 bottom: 0}
            empty_text := Label{
                text: "Loading inventory…"
                draw_text.color: theme.color_text_meta
                draw_text.text_style: theme.font_body_s
            }
        }
        empty_block := View{
            width: Fit height: Fit
            margin: Inset{top: 0 left: 0 right: 0 bottom: 0}
            flow: Down spacing: 10 align: Align{x: 0.5 y: 0.5}
            table_empty_icon := mod.widgets.IconSearch{}
            table_empty_title := Label{
                text: "No resources match"
                draw_text.color: mod.tokens.text
                draw_text.text_style: theme.font_title_s
            }
            table_empty_detail := Label{
                text: ""
                draw_text.color: theme.color_text_meta
                draw_text.text_style: theme.font_body_s
            }
            clear_filters_empty := mod.widgets.FilterChip{width: Fit text: "Clear filters"}
        }
    }

    mod.widgets.ResourceTableBase = #(ResourceTable::register_widget(vm))
    mod.widgets.ResourceTable = set_type_default() do mod.widgets.ResourceTableBase{
        width: Fill height: Fill
        draw_bar: mod.draw.DrawTableBar{ draw_depth: 4.0 }
        draw_sheen: mod.draw.DrawTableSheen{ draw_depth: 4.0 }
        list := PortalList{
            width: Fill height: Fill
            spacing: 0
            scroll_bar: ScrollBar{}
            Row := CachedView{TableRow{}}
            // Not a CachedView: a fill-height cached texture stalled the app at 100% CPU.
            Empty := TableEmpty{}
        }
    }
}

#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawTableBar {
    #[deref]
    pub draw_super: DrawQuad,
}

#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawTableSheen {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub alpha: f32,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ResourceTable {
    #[deref]
    view: View,
    #[live]
    draw_bar: DrawTableBar,
    #[live]
    draw_sheen: DrawTableSheen,
    #[rust]
    data: Data,

    #[rust]
    pressed: Option<usize>,

    #[rust]
    hover: Option<usize>,

    #[rust]
    selected_index: Option<usize>,

    #[rust]
    facet_rank: FacetRank,

    /// First visible item and its sub-row offset at the last draw; a change means the list scrolled.
    #[rust]
    list_scroll: (usize, f64),
    #[rust]
    reduced_motion: bool,
    /// Where the selected row sat at the last draw, in window pixels.
    #[rust]
    bar_target: Option<Rect>,
    /// The selection bar's current top edge, gliding toward `bar_target`.
    #[rust]
    bar_y: Option<f64>,
    /// Where the hovered row sat when last drawn; kept so its sheen can fade out.
    #[rust]
    hover_rect: Option<Rect>,
    #[rust]
    hover_fade: Fade,
    /// A tip change from the last hover, for the app to apply once it reads the actions.
    #[rust]
    pending_tip: Option<TipRequest>,
    #[rust]
    next_frame: NextFrame,
    #[rust]
    last_tick: Option<f64>,
    /// The column the loaded rows are sorted by; `None` keeps the store's order.
    #[rust]
    sort: Option<(SortKey, SortDir)>,
    /// Display position → index into the loaded rows. Rebuilt only when the rows
    /// or the sort change; the store itself is never reordered.
    #[rust]
    order: Vec<usize>,
    /// Feedback that stands in for the status line until the sort or the page changes.
    #[rust]
    status_note: Option<String>,
    /// The CHANGED rail's window. Applied in memory to the loaded rows; kept
    /// beside the filter so it is never saved with a view.
    #[rust]
    changed: ChangedWithin,
}

impl ResourceTable {
    pub(crate) fn loaded_rows(&self) -> &[Row] {
        self.data.loaded_rows()
    }

    /// The loaded rows in display order.
    pub(crate) fn display_rows(&self) -> impl Iterator<Item = &Row> + '_ {
        self.order
            .iter()
            .filter_map(|&index| self.data.visible_row(index))
    }

    pub(crate) fn sort(&self) -> Option<(SortKey, SortDir)> {
        self.sort
    }

    /// The row at a display position.
    fn display_row(&self, position: usize) -> Option<&Row> {
        self.order
            .get(position)
            .and_then(|&index| self.data.visible_row(index))
    }

    /// Recomputes the display order for the current rows, window and sort, and
    /// keeps the selection's position in step with it. When the display empties
    /// the selection clears, and when rows return, or the selected row is hidden,
    /// the first shown row is selected.
    fn rebuild_order(&mut self) {
        let was_empty = self.order.is_empty();
        let rows = self.data.loaded_rows();
        let kept = changed_positions(rows, self.changed, now_ms());
        self.order = sorted_order(rows, kept, self.sort);
        let change = display_change(
            was_empty,
            self.order.is_empty(),
            self.data.selected_row().is_some(),
        );
        match change {
            DisplayChange::Clear => {
                self.data.clear_selection();
            }
            DisplayChange::SelectFirst => {
                if let Some(row) = self.display_row(0).cloned() {
                    self.data.select_automatically(row);
                }
            }
            DisplayChange::Keep => {}
        }
        // A selection the window hides moves to the first shown row, so the
        // inspector never describes a row the table does not show.
        let hidden = self
            .data
            .selected_row()
            .is_some_and(|selected| !self.display_rows().any(|row| row.key == selected.key));
        if hidden && let Some(row) = self.display_row(0).cloned() {
            self.data.select_automatically(row);
        }
        self.selected_index = self.selected_position();
    }

    pub(crate) fn changed_within(&self) -> ChangedWithin {
        self.changed
    }

    /// Applies a CHANGED window to the loaded rows, composed with the sort.
    pub(crate) fn set_changed_within(&mut self, cx: &mut Cx, window: ChangedWithin) {
        if self.changed == window {
            return;
        }
        self.changed = window;
        clear_note_on_view_change(&mut self.status_note, true);
        self.pressed = None;
        self.clear_hover();
        self.rebuild_order();
        self.view.redraw(cx);
    }

    /// Where the selected row sits in display order, if it is loaded.
    fn selected_position(&self) -> Option<usize> {
        let selected = self.data.selected_row()?;
        let is_selected = |position: usize| {
            self.display_row(position)
                .is_some_and(|row| row.key == selected.key)
        };
        self.selected_index
            .filter(|&position| is_selected(position))
            .or_else(|| (0..self.order.len()).find(|&position| is_selected(position)))
    }

    /// Steps the selection through the display order. Returns the position and
    /// row it lands on, or `None` when it would not move.
    pub fn move_selection(&mut self, step: SelectionStep) -> Option<(usize, Row)> {
        let target = step_position(self.selected_position(), step, self.order.len())?;
        let row = self.display_row(target)?.clone();
        Some((target, row))
    }

    /// Cycles the sort for `key` (ascending, descending, off), keeps the
    /// selection in view and redraws. The caller refreshes the status line.
    pub(crate) fn cycle_sort(&mut self, cx: &mut Cx, key: SortKey) {
        self.sort = next_sort(self.sort, key);
        clear_note_on_view_change(&mut self.status_note, true);
        self.pressed = None;
        self.clear_hover();
        self.rebuild_order();
        if let Some(position) = self.selected_index {
            self.scroll_selection_into_view(cx, position, self.reduced_motion);
        }
        self.view.redraw(cx);
    }

    /// Replaces the status line with `note` until the sort or the page changes.
    pub(crate) fn set_status_note(&mut self, note: Option<String>) {
        self.status_note = note;
    }

    pub fn apply_filter_result(
        &mut self,
        cx: &mut Cx,
        filter: Filter,
        result: Result<(), String>,
    ) -> bool {
        let accepted = apply_filter_enqueue_result(&mut self.data, filter, result);
        clear_note_on_view_change(&mut self.status_note, accepted);
        self.view.redraw(cx);
        accepted
    }

    pub fn clicked_row(&mut self, cx: &mut Cx, actions: &Actions) -> Option<Row> {
        self.track_hover(cx, actions);
        let index = self.click_index(cx, actions)?;
        // A row click hands the keyboard to the table, so plain keys move it again
        // rather than the button or header that held focus.
        cx.set_key_focus(Area::Empty);
        self.selected_index = Some(index);
        let row = self.display_row(index)?;
        (!self
            .data
            .selected_row()
            .is_some_and(|selected| selected.key == row.key))
        .then(|| row.clone())
    }

    /// True when the empty state's "Clear filters" button was clicked.
    pub fn empty_clear_clicked(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        let list = self.view.portal_list(cx, ids!(list));
        let mut clicked = false;
        for (_, item) in list.items_with_actions(actions) {
            clicked |= item.button(cx, ids!(clear_filters_empty)).clicked(actions);
        }
        clicked
    }

    fn click_index(&mut self, cx: &mut Cx, actions: &Actions) -> Option<usize> {
        let list = self.view.portal_list(cx, ids!(list));
        let mut clicked = None;
        for (index, item) in list.items_with_actions(actions) {
            let head = item.view(cx, ids!(row_head));
            if let Some(down) = head.finger_down(actions)
                && down.device.is_primary_hit()
            {
                self.pressed = Some(index);
            }
            if let Some(up) = head.finger_up(actions) {
                let pressed = self.pressed.take();
                if up.is_over && up.device.is_primary_hit() && pressed == Some(index) {
                    clicked = Some(index);
                }
            }
        }
        clicked
    }

    fn track_hover(&mut self, cx: &mut Cx, actions: &Actions) {
        let list = self.view.portal_list(cx, ids!(list));
        let mut changed = false;
        for (index, item) in list.items_with_actions(actions) {
            let head = item.view(cx, ids!(row_head));
            if head.finger_hover_in(actions).is_some() && self.hover != Some(index) {
                self.set_hover(Some(index));
                self.pending_tip = Some(match row_tip(cx, &item) {
                    Some(text) => TipRequest::Show {
                        rect: head.area().rect(cx),
                        text,
                        side: TooltipPosition::Bottom,
                    },
                    None => TipRequest::Hide,
                });
                changed = true;
            }
            if head.finger_hover_out(actions).is_some() && self.hover == Some(index) {
                self.set_hover(None);
                self.pending_tip = Some(TipRequest::Hide);
                changed = true;
            }
        }
        if changed {
            self.view.redraw(cx);
        }
    }

    /// The tip the last hover asked for, if any; the app applies it once.
    pub(crate) fn take_tip(&mut self) -> Option<TipRequest> {
        self.pending_tip.take()
    }

    /// Sets the hovered row; the sheen fades toward it (snapping under reduced motion).
    fn set_hover(&mut self, hover: Option<usize>) {
        self.hover = hover;
        self.hover_fade.target = if hover.is_some() { 1.0 } else { 0.0 };
        if self.reduced_motion {
            self.hover_fade.value = self.hover_fade.target;
        }
    }

    /// Drops the hover and its sheen at once, with no fade.
    fn clear_hover(&mut self) {
        self.hover = None;
        self.hover_fade = Fade::default();
        self.hover_rect = None;
    }

    /// Read back by the integration tests to prove the toggle reached this panel.
    #[cfg(test)]
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Mirrors the inspector's motion toggle. Turning it on snaps every motion
    /// in the table to rest and stops the frame ticks.
    pub fn set_reduced_motion(&mut self, cx: &mut Cx, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.next_frame = NextFrame::default();
            self.last_tick = None;
            self.bar_y = self.bar_target.map(|target| target.pos.y);
            self.hover_fade.value = self.hover_fade.target;
            self.view.redraw(cx);
        }
    }

    /// One frame of glide and fade. The draw that follows requests the next
    /// frame only while something is still moving.
    pub(super) fn tick(&mut self, cx: &mut Cx, time: f64) {
        let dt = self
            .last_tick
            .map_or(1.0 / 60.0, |last| (time - last).clamp(0.0, MAX_STEP));
        self.last_tick = Some(time);
        if let (Some(target), Some(y)) = (self.bar_target, self.bar_y) {
            self.bar_y = Some(glide(y, target.pos.y, dt));
        }
        self.hover_fade.step(HOVER_RATE, dt);
        if !self.motion_pending() {
            self.last_tick = None;
        }
        self.view.redraw(cx);
    }

    /// Whether the selection bar or the hover sheen is still moving.
    fn motion_pending(&self) -> bool {
        let bar_moving = match (self.bar_target, self.bar_y) {
            (Some(target), Some(y)) => y != target.pos.y,
            _ => false,
        };
        bar_moving || !self.hover_fade.settled()
    }

    pub fn filter(&self) -> crate::data::Filter {
        self.data.filter().clone()
    }
    pub fn summary(&self) -> String {
        self.data.summary()
    }

    pub fn counts(&self) -> Option<crate::data::Counts> {
        self.data.counts().cloned()
    }

    pub fn status_line(&self) -> String {
        self.status_note
            .clone()
            .unwrap_or_else(|| self.scoped_status())
    }

    /// The store's status, with the CHANGED window named while one is active.
    fn scoped_status(&self) -> String {
        let line = self.data.status_line();
        match self.changed.label() {
            Some(label) => {
                let shown = u64::try_from(self.order.len()).unwrap_or(u64::MAX);
                format!("{line} · {} {label}", cmdb_ui::naming::grouped(shown))
            }
            None => line,
        }
    }

    pub fn estate(&self) -> &crate::data::Estate {
        self.data.estate()
    }

    pub fn estate_error(&self) -> Option<&str> {
        self.data.estate_error()
    }

    pub fn inventory_error(&self) -> Option<&str> {
        self.data.inventory_error()
    }

    pub fn estate_loaded(&self) -> bool {
        self.data.estate_loaded()
    }

    pub fn apply_estate(
        &mut self,
        cx: &mut Cx,
        estate: crate::data::Estate,
        error: Option<String>,
    ) {
        self.data.set_estate(estate, error);
        self.view.redraw(cx);
    }

    pub fn graph_status(&self) -> String {
        self.data.graph_status()
    }

    /// Rows the table shows: the loaded rows after the CHANGED window, in display order.
    pub fn visible_len(&self) -> usize {
        self.order.len()
    }

    /// The neighbouring row `direction` steps away (`0` moves nothing).
    #[cfg(test)]
    pub fn adjacent_visible_row(&mut self, direction: isize) -> Option<(usize, Row)> {
        self.move_selection(SelectionStep::By(direction))
    }

    /// The display position of the loaded row with `key`, if the table shows it.
    pub(crate) fn display_position(&self, key: &str) -> Option<usize> {
        (0..self.order.len())
            .find(|&position| self.display_row(position).is_some_and(|row| row.key == key))
    }

    pub fn record_selected_visible_index(&mut self, position: usize) {
        if self.display_row(position).is_some() {
            self.selected_index = Some(position);
        }
    }

    pub fn scroll_selection_into_view(&mut self, cx: &mut Cx, index: usize, reduced_motion: bool) {
        let list = self.view.portal_list(cx, ids!(list));
        let first = list.first_id();
        let end = first.saturating_add(list.visible_items());
        if index < first || index >= end {
            if reduced_motion {
                list.keep_index_visible(cx, index);
            } else {
                list.smooth_scroll_to(cx, index, 12.0, Some(8), 12.0);
            }
        }
    }

    pub fn stop_scrolling(&mut self, cx: &mut Cx) {
        self.view.portal_list(cx, ids!(list)).stop_scrolling();
    }

    pub(crate) fn selected_key(&self) -> Option<String> {
        self.data.selected_row().map(|row| row.key.clone())
    }

    pub fn selected_row(&self) -> Option<Row> {
        self.data.selected_row().cloned()
    }

    pub fn options(&self, facet: crate::data::Facet) -> Vec<String> {
        self.facet_rank.rank(facet, self.data.options(facet))
    }

    /// Loaded rows that carry `value` under `facet`; `None` if never observed.
    /// With a CHANGED window active, counts only the rows the table shows.
    pub fn facet_count(&self, facet: crate::data::Facet, value: &str) -> Option<u64> {
        let loaded = self.data.facet_count(facet, value)?;
        if self.changed == ChangedWithin::Any {
            return Some(loaded);
        }
        let shown = self
            .display_rows()
            .filter(|row| match facet {
                crate::data::Facet::Account => row.account == value,
                crate::data::Facet::Region => row.region == value,
                crate::data::Facet::Kind => row.kind == value,
            })
            .count();
        u64::try_from(shown).ok()
    }

    /// Re-learns the facet order only from the unfiltered inventory.
    fn learn_facet_rank(&mut self) {
        if *self.data.filter() == Filter::default() && self.changed == ChangedWithin::Any {
            self.facet_rank.learn(self.data.loaded_rows());
        }
    }

    #[cfg(test)]
    pub fn graph(&self) -> crate::data::Graph {
        self.data.visual_graph()
    }

    pub(crate) fn graph_node_count(&self) -> usize {
        self.data.visual_node_count()
    }

    pub fn visual_graph_ref(&self) -> std::borrow::Cow<'_, crate::data::Graph> {
        self.data.visual_graph_ref()
    }

    pub fn apply_snapshot(
        &mut self,
        cx: &mut Cx,
        counts: crate::data::Counts,
        rows: Vec<Row>,
        total_matching: u64,
        has_more: bool,
        error: Option<String>,
    ) {
        apply_snapshot_data(
            &mut self.data,
            counts,
            rows,
            total_matching,
            has_more,
            error,
        );
        clear_note_on_view_change(&mut self.status_note, true);
        self.rebuild_order();
        self.learn_facet_rank();
        self.pressed = None;
        self.clear_hover();
        self.view.redraw(cx);
    }

    pub fn apply_portable_error(&mut self, cx: &mut Cx, error: String, preserve_view: bool) {
        super::table::state::apply_portable_error_data(&mut self.data, error, preserve_view);
        clear_note_on_view_change(&mut self.status_note, true);
        if !preserve_view {
            self.rebuild_order();
            self.pressed = None;
            self.clear_hover();
        }
        self.view.redraw(cx);
    }

    pub fn begin_more(&mut self) -> Option<crate::data::Filter> {
        self.data.begin_more()
    }

    pub fn apply_more(
        &mut self,
        cx: &mut Cx,
        filter: &crate::data::Filter,
        rows: Vec<Row>,
        has_more: bool,
        error: Option<String>,
    ) -> bool {
        let accepted = self.data.apply_more(filter, rows, has_more, error);
        if accepted {
            clear_note_on_view_change(&mut self.status_note, true);
            self.clear_hover();
            self.rebuild_order();
            self.learn_facet_rank();
            self.view.redraw(cx);
        }
        accepted
    }

    pub fn apply_graph(
        &mut self,
        cx: &mut Cx,
        graph: crate::data::Graph,
        error: Option<String>,
    ) -> bool {
        let accepted = apply_graph_data(&mut self.data, graph, error);
        if accepted {
            self.view.redraw(cx);
        }
        accepted
    }

    pub fn set_loading(&mut self, loading: bool) {
        self.data.set_loading(loading);
    }

    pub fn row_for_id(&self, id: &str) -> Option<Row> {
        self.data.row_for_key(id).cloned()
    }

    pub fn row_for_node(&self, node: &inventory_read::model::GraphNode) -> Option<Row> {
        self.data.row_for_node(node).cloned()
    }

    pub fn apply_selection_result(
        &mut self,
        cx: &mut Cx,
        row: Row,
        result: Result<(), String>,
    ) -> bool {
        let changed = apply_selection_enqueue_result(&mut self.data, row, result);
        self.view.redraw(cx);
        changed
    }

    /// Selects `row` for the explorer, keeping the loaded graph.
    pub fn apply_explore_selection(&mut self, cx: &mut Cx, row: Row) -> bool {
        let changed = self.data.select_row_keeping_graph(row);
        self.view.redraw(cx);
        changed
    }

    /// Clears the selection for the explorer, keeping the loaded graph.
    pub fn deselect_keeping_graph(&mut self, cx: &mut Cx) -> bool {
        let changed = self.data.deselect_keeping_graph();
        self.view.redraw(cx);
        changed
    }

    pub fn graph_request_failed(&mut self, cx: &mut Cx, error: String) {
        self.data.set_graph_error(Some(error));
        self.view.redraw(cx);
    }

    pub fn clear_selection(&mut self, cx: &mut Cx) -> bool {
        if !self.data.choose_no_selection() {
            return false;
        }
        self.view.redraw(cx);
        true
    }

    fn draw_list(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        // Any scroll, whole-row or sub-row, moves the rows under the pointer.
        let scroll = (list.first_id(), list.first_scroll());
        let scrolled = scroll != self.list_scroll;
        if scrolled {
            self.list_scroll = scroll;
            self.clear_hover();
        }
        let visible = self.order.len();
        list.set_item_range(cx, 0, item_count(visible));
        if visible == 0 {
            self.bar_target = None;
            self.bar_y = None;
            // The list's own turtle is the viewport the empty block centres in.
            let table_height = cx.turtle().size().y;
            draw_empty(
                cx,
                list,
                &self.scoped_status(),
                self.data.is_loading(),
                table_height,
            );
        } else {
            self.draw_rows(cx, list, scrolled);
        }
    }

    fn draw_rows(&mut self, cx: &mut Cx2d, list: &mut PortalList, scrolled: bool) {
        let accounts = self.data.counts().is_some_and(|counts| counts.accounts > 1);
        let selected_key = self.selected_key();
        let now = now_ms();
        let mut kind = String::new();
        let mut selected_rect = None;
        let mut hovered_rect = None;
        while let Some(item_id) = list.next_visible_item(cx) {
            let Some(row) = self.display_row(item_id) else {
                continue;
            };
            let item = list.item(cx, item_id, id!(Row));
            cmdb_ui::naming::write_friendly_kind(&row.kind, &mut kind);
            Self::fill_row(cx, &item, row, &kind, accounts, row_bucket(row, now));
            item.draw_all_unscoped(cx);
            let rect = item.area().rect(cx);
            if selected_key.as_deref() == Some(row.key.as_str()) {
                selected_rect = Some(rect);
            }
            if self.hover == Some(item_id) {
                hovered_rect = Some(rect);
            }
        }
        self.bar_target = selected_rect;
        // Scrolling, reduced motion and a bar with no place yet all land on the
        // row; only a selection change glides.
        self.bar_y = match selected_rect {
            None => None,
            Some(target) => Some(place_bar(
                self.bar_y,
                target.pos.y,
                scrolled || self.reduced_motion,
            )),
        };
        if hovered_rect.is_some() {
            self.hover_rect = hovered_rect;
        }
        self.draw_motion(cx);
    }

    /// Draws the selection bar and the hover sheen over the rows, and asks for
    /// the next frame only while either is still moving.
    fn draw_motion(&mut self, cx: &mut Cx2d) {
        if let (Some(target), Some(y)) = (self.bar_target, self.bar_y) {
            let bar = Rect {
                pos: dvec2(target.pos.x, y),
                size: target.size,
            };
            self.draw_bar.draw_abs(cx, bar);
        }
        let sheen = f32_of(self.hover_fade.value);
        if let Some(rect) = self.hover_rect
            && sheen > 0.0
        {
            self.draw_sheen.alpha = sheen;
            self.draw_sheen.draw_abs(cx, rect);
        }
        if self.motion_pending() {
            self.next_frame = cx.new_next_frame();
        }
    }

    fn fill_row(
        cx: &mut Cx2d,
        item: &WidgetRef,
        row: &Row,
        kind: &str,
        accounts: bool,
        bucket: Option<AgeBucket>,
    ) {
        let name = cmdb_ui::naming::short_name(&row.name, &row.id);
        item.label(cx, ids!(name)).set_text(cx, name);
        item.label(cx, ids!(res_id))
            .set_text(cx, if name == row.id { "" } else { &row.id });
        item.label(cx, ids!(kind)).set_text(cx, kind);
        item.label(cx, ids!(region)).set_text(cx, &row.region);
        item.view(cx, ids!(account_cell)).set_visible(cx, accounts);
        item.label(cx, ids!(account)).set_text(cx, &row.account);

        let mut pill = item.view(cx, ids!(kind_pill));
        let mut label = item.label(cx, ids!(kind));
        if kind_pill_hugs(kind) {
            script_apply_eval!(cx, pill, { width: mod.turtle.Fit });
            script_apply_eval!(cx, label, { width: mod.turtle.Fit });
        } else {
            script_apply_eval!(cx, pill, { width: mod.turtle.Fill });
            script_apply_eval!(cx, label, { width: mod.turtle.Fill });
        }
        let fill = badge::pill_fill(&row.kind);
        let border = badge::pill_border(&row.kind);
        script_apply_eval!(cx, pill, { draw_bg +: { color: #(fill), border_color: #(border) } });

        let mut dot = item.view(cx, ids!(age_dot));
        match bucket.and_then(AgeBucket::dot_rgb) {
            Some(rgb) => {
                let colour = badge::hex(rgb);
                dot.set_visible(cx, true);
                script_apply_eval!(cx, dot, { draw_bg +: { color: #(colour) } });
            }
            None => dot.set_visible(cx, false),
        }
    }
}

/// Feedback such as "Copied … as CSV" describes the rows the table showed when
/// it was made. It is dropped as soon as the table shows different rows.
pub(crate) fn clear_note_on_view_change(note: &mut Option<String>, view_changed: bool) {
    if view_changed {
        *note = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_status_note_when_the_shown_view_changes_then_the_note_is_cleared() {
        let mut note = Some("Copied 1,206 rows as CSV".to_owned());
        clear_note_on_view_change(&mut note, true);
        assert_eq!(note, None);
    }

    #[test]
    fn given_a_status_note_when_the_shown_view_is_unchanged_then_the_note_stays() {
        let mut note = Some("Copied 1 row as CSV".to_owned());
        clear_note_on_view_change(&mut note, false);
        assert_eq!(note.as_deref(), Some("Copied 1 row as CSV"));
    }

    #[test]
    fn given_a_selection_when_paged_then_it_moves_ten_and_stops_at_the_ends() {
        assert_eq!(step_position(Some(3), SelectionStep::By(10), 25), Some(13));
        assert_eq!(step_position(Some(20), SelectionStep::By(10), 25), Some(24));
        assert_eq!(step_position(Some(4), SelectionStep::By(-10), 25), Some(0));
        assert_eq!(step_position(Some(24), SelectionStep::By(10), 25), None);
    }

    #[test]
    fn given_no_selection_when_stepped_then_forward_starts_first_and_back_starts_last() {
        assert_eq!(step_position(None, SelectionStep::By(1), 5), Some(0));
        assert_eq!(step_position(None, SelectionStep::By(-1), 5), Some(4));
        assert_eq!(step_position(None, SelectionStep::By(10), 5), Some(0));
    }

    #[test]
    fn given_home_or_end_then_the_first_or_last_loaded_row_is_chosen() {
        assert_eq!(step_position(Some(7), SelectionStep::First, 9), Some(0));
        assert_eq!(step_position(Some(2), SelectionStep::Last, 9), Some(8));
        assert_eq!(step_position(Some(0), SelectionStep::First, 9), None);
        assert_eq!(step_position(None, SelectionStep::Last, 9), Some(8));
    }

    #[test]
    fn given_no_rows_or_a_zero_step_then_nothing_moves() {
        assert_eq!(step_position(None, SelectionStep::By(1), 0), None);
        assert_eq!(step_position(None, SelectionStep::Last, 0), None);
        assert_eq!(step_position(Some(2), SelectionStep::By(0), 9), None);
    }
}
