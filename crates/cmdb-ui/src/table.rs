mod badge;
mod facet_rank;
mod glide;
mod state;
mod widget;

use facet_rank::FacetRank;

use state::{
    apply_filter_enqueue_result, apply_graph_data, apply_selection_enqueue_result,
    apply_snapshot_data,
};
use widget::{draw_empty, item_count};

use makepad_widgets::*;

use crate::dag::motion::{Fade, MAX_STEP};
use crate::dag::view::f32_of;
use crate::data::{Data, Filter, Row};
use glide::glide;

/// Approach rate (1/s) of the hover sheen fade.
const HOVER_RATE: f64 = 12.0;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // Drawn over the rows: the selection bar and its faint tint, and the hover
    // sheen. Both are their own quads, so they move without touching the
    // cached row textures. Colours are the accent teal #42d6c4 in premultiplied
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
            View{
                width: Fill height: Fill
                flow: Right spacing: 0
                align: Align{y: 0.5}
                padding: Inset{left: 21 right: 24 top: 0 bottom: 0}
                // Every cell is a Fill-width label inside a sized View: Makepad lays
                // out Fill-width and fixed-width labels with different line boxes, so
                // mixing them put the ID/NAME text 2px above ACCOUNT/REGION/KIND.
                View{width: Fill height: Fit padding: Inset{right: 16}
                    name := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: #e0ebf5 draw_text.text_style: theme.font_body_s}
                }
                View{width: Fill height: Fit padding: Inset{right: 16}
                    res_id := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: #b8c9d6 draw_text.text_style: theme.font_code}
                }
                View{width: mod.widgets.cmdb_col_kind height: Fit padding: Inset{right: 16}
                    // The pill's fill and border are set per row from the kind's badge hue.
                    // Hugs its text, left-aligned in the column.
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
                    region := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: #b8c9d6 draw_text.text_style: theme.font_body_s}
                }
                account_cell := View{width: mod.widgets.cmdb_col_account height: Fit
                    account := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: #b8c9d6 draw_text.text_style: theme.font_body_s}
                }
            }
        }
        SolidView{width: Fill height: 1 draw_bg.color: theme.color_u_1}
    }

    // The single empty item (see table/widget.rs). While loading it shows only
    // the loading text; otherwise the empty block. Rust sets each block's top
    // margin so it sits centred in the table.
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
            table_empty_title := Label{
                text: "No resources match"
                draw_text.color: #eff6fc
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
    #[rust]
    next_frame: NextFrame,
    #[rust]
    last_tick: Option<f64>,
}

impl ResourceTable {
    pub(crate) fn loaded_rows(&self) -> &[Row] {
        self.data.loaded_rows()
    }

    pub fn apply_filter_result(
        &mut self,
        cx: &mut Cx,
        filter: Filter,
        result: Result<(), String>,
    ) -> bool {
        let accepted = apply_filter_enqueue_result(&mut self.data, filter, result);
        self.view.redraw(cx);
        accepted
    }

    pub fn clicked_row(&mut self, cx: &mut Cx, actions: &Actions) -> Option<Row> {
        self.track_hover(cx, actions);
        let index = self.click_index(cx, actions)?;
        self.selected_index = Some(index);
        let row = self.data.visible_row(index)?;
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
                changed = true;
            }
            if head.finger_hover_out(actions).is_some() && self.hover == Some(index) {
                self.set_hover(None);
                changed = true;
            }
        }
        if changed {
            self.view.redraw(cx);
        }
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

    pub fn counts(&self) -> crate::data::Counts {
        self.data.counts().clone()
    }

    pub fn status_line(&self) -> String {
        self.data.status_line()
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

    pub fn visible_len(&self) -> usize {
        self.data.visible_len()
    }

    pub fn adjacent_visible_row(&mut self, direction: i32) -> Option<(usize, Row)> {
        let len = self.data.visible_len();
        let last = len.checked_sub(1)?;
        if direction == 0 {
            return None;
        }
        let selected = self.data.selected_row().and_then(|selected| {
            self.selected_index
                .filter(|&index| {
                    self.data
                        .visible_row(index)
                        .is_some_and(|row| row.key == selected.key)
                })
                .or_else(|| {
                    (0..len).find(|&index| {
                        self.data
                            .visible_row(index)
                            .is_some_and(|row| row.key == selected.key)
                    })
                })
        });
        let index = match (selected, direction.signum()) {
            (Some(index), 1) => index.saturating_add(1).min(last),
            (Some(index), -1) => index.saturating_sub(1),
            (None, 1) => 0,
            (None, -1) => last,
            _ => return None,
        };
        if selected == Some(index) {
            return None;
        }
        self.data
            .visible_row(index)
            .cloned()
            .map(|row| (index, row))
    }

    pub fn record_selected_visible_index(&mut self, index: usize) {
        if self.data.visible_row(index).is_some() {
            self.selected_index = Some(index);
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
    pub fn facet_count(&self, facet: crate::data::Facet, value: &str) -> Option<u64> {
        self.data.facet_count(facet, value)
    }

    /// Re-learns the facet order only from the unfiltered inventory.
    fn learn_facet_rank(&mut self) {
        if *self.data.filter() == Filter::default() {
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
        self.selected_index = self.data.selected_row().and_then(|selected| {
            (0..self.data.visible_len()).find(|&index| {
                self.data
                    .visible_row(index)
                    .is_some_and(|row| row.key == selected.key)
            })
        });
        self.learn_facet_rank();
        self.pressed = None;
        self.clear_hover();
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

    pub fn graph_request_failed(&mut self, cx: &mut Cx, error: String) {
        self.data.set_graph_error(Some(error));
        self.view.redraw(cx);
    }

    pub fn clear_selection(&mut self, cx: &mut Cx) -> bool {
        if !self.data.clear_selection() {
            return false;
        }
        self.view.redraw(cx);
        true
    }

    fn draw_list(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        // Any scroll, whole-row or sub-row, moves the rows under the pointer.
        let scroll = (list.first_id(), list.first_scroll());
        if scroll != self.list_scroll {
            self.list_scroll = scroll;
            self.clear_hover();
        }
        let visible = self.data.visible_len();
        list.set_item_range(cx, 0, item_count(visible));
        if visible == 0 {
            self.bar_target = None;
            self.bar_y = None;
            // The list's own turtle is the viewport the empty block centres in.
            let table_height = cx.turtle().size().y;
            draw_empty(
                cx,
                list,
                &self.data.status_line(),
                self.data.is_loading(),
                table_height,
            );
        } else {
            self.draw_rows(cx, list);
        }
    }

    fn draw_rows(&mut self, cx: &mut Cx2d, list: &mut PortalList) {
        let accounts = self.data.counts().accounts > 1;
        let selected_key = self.selected_key();
        let mut kind = String::new();
        let mut selected_rect = None;
        let mut hovered_rect = None;
        while let Some(item_id) = list.next_visible_item(cx) {
            let Some(row) = self.data.visible_row(item_id) else {
                continue;
            };
            let item = list.item(cx, item_id, id!(Row));
            cmdb_ui::naming::write_friendly_kind(&row.kind, &mut kind);
            Self::fill_row(cx, &item, row, &kind, accounts);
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
        // A bar that has just come into view, or any bar under reduced motion,
        // lands on its row; otherwise it keeps gliding from where it was.
        self.bar_y = match selected_rect {
            None => None,
            Some(target) if self.reduced_motion => Some(target.pos.y),
            Some(target) => Some(self.bar_y.unwrap_or(target.pos.y)),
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

    fn fill_row(cx: &mut Cx2d, item: &WidgetRef, row: &Row, kind: &str, accounts: bool) {
        let name = cmdb_ui::naming::short_name(&row.name, &row.id);
        item.label(cx, ids!(name)).set_text(cx, name);
        item.label(cx, ids!(res_id))
            .set_text(cx, if name == row.id { "" } else { &row.id });
        item.label(cx, ids!(kind)).set_text(cx, kind);
        item.label(cx, ids!(region)).set_text(cx, &row.region);
        item.view(cx, ids!(account_cell)).set_visible(cx, accounts);
        item.label(cx, ids!(account)).set_text(cx, &row.account);

        let mut pill = item.view(cx, ids!(kind_pill));
        let fill = badge::pill_fill(&row.kind);
        let border = badge::pill_border(&row.kind);
        script_apply_eval!(cx, pill, { draw_bg +: { color: #(fill), border_color: #(border) } });
    }
}
