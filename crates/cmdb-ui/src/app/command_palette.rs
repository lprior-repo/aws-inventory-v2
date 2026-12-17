//! The command palette's app side: opening and closing its overlay, matching as
//! the query changes, the keys it owns while open, and running a result.

use super::*;
use crate::dag::estate::EstateMap;
use crate::dag::widget::DagView;
use crate::palette::{
    MAX_ITEMS, PaletteAction, PaletteItem, app_applies_typing, palette_matches,
    retake_palette_focus,
};

/// Draws given to the palette's input to take the keyboard after it opens.
const PALETTE_FOCUS_ATTEMPTS: u8 = 8;

/// One result slot, top to bottom: its wrapper, its row button and the glyph for each kind
/// of result.
struct PaletteSlotIds {
    slot: &'static [LiveId],
    row: &'static [LiveId],
    action_icon: &'static [LiveId],
    resource_icon: &'static [LiveId],
    category: &'static [LiveId],
}

const PALETTE_SLOTS: [PaletteSlotIds; MAX_ITEMS] = [
    PaletteSlotIds {
        slot: ids!(palette_slot_0),
        row: ids!(palette_row_0),
        action_icon: ids!(palette_row_0_action),
        resource_icon: ids!(palette_row_0_resource),
        category: ids!(palette_row_0_category),
    },
    PaletteSlotIds {
        slot: ids!(palette_slot_1),
        row: ids!(palette_row_1),
        action_icon: ids!(palette_row_1_action),
        resource_icon: ids!(palette_row_1_resource),
        category: ids!(palette_row_1_category),
    },
    PaletteSlotIds {
        slot: ids!(palette_slot_2),
        row: ids!(palette_row_2),
        action_icon: ids!(palette_row_2_action),
        resource_icon: ids!(palette_row_2_resource),
        category: ids!(palette_row_2_category),
    },
    PaletteSlotIds {
        slot: ids!(palette_slot_3),
        row: ids!(palette_row_3),
        action_icon: ids!(palette_row_3_action),
        resource_icon: ids!(palette_row_3_resource),
        category: ids!(palette_row_3_category),
    },
    PaletteSlotIds {
        slot: ids!(palette_slot_4),
        row: ids!(palette_row_4),
        action_icon: ids!(palette_row_4_action),
        resource_icon: ids!(palette_row_4_resource),
        category: ids!(palette_row_4_category),
    },
    PaletteSlotIds {
        slot: ids!(palette_slot_5),
        row: ids!(palette_row_5),
        action_icon: ids!(palette_row_5_action),
        resource_icon: ids!(palette_row_5_resource),
        category: ids!(palette_row_5_category),
    },
    PaletteSlotIds {
        slot: ids!(palette_slot_6),
        row: ids!(palette_row_6),
        action_icon: ids!(palette_row_6_action),
        resource_icon: ids!(palette_row_6_resource),
        category: ids!(palette_row_6_category),
    },
    PaletteSlotIds {
        slot: ids!(palette_slot_7),
        row: ids!(palette_row_7),
        action_icon: ids!(palette_row_7_action),
        resource_icon: ids!(palette_row_7_resource),
        category: ids!(palette_row_7_category),
    },
];

impl App {
    pub(super) fn palette_open(&self, cx: &mut Cx) -> bool {
        self.ui.modal(cx, ids!(palette)).is_open()
    }

    pub(super) fn toggle_command_palette(&mut self, cx: &mut Cx) {
        if self.palette_open(cx) {
            self.close_command_palette(cx);
        } else {
            self.open_command_palette(cx);
        }
    }

    fn open_command_palette(&mut self, cx: &mut Cx) {
        self.palette_query.clear();
        self.palette_cursor = 0;
        self.palette_items = self.palette_items_for(cx, "");
        self.ui.text_input(cx, ids!(palette_input)).set_text(cx, "");
        self.render_palette(cx);
        self.ui.modal(cx, ids!(palette)).open(cx);
        self.focus_palette_attempts = PALETTE_FOCUS_ATTEMPTS;
        self.ui.redraw(cx);
    }

    /// Closes the palette and hands the keyboard back where it was. Does nothing
    /// when the palette is already closed.
    pub(super) fn close_command_palette(&mut self, cx: &mut Cx) {
        self.focus_palette_attempts = 0;
        cx.set_key_focus(Area::Empty);
        self.ui.modal(cx, ids!(palette)).close(cx);
    }

    /// Matches `query` against the loaded rows, reading them where the table
    /// keeps them.
    fn palette_items_for(&self, cx: &mut Cx, query: &str) -> Vec<PaletteItem> {
        self.table(cx).borrow::<ResourceTable>().map_or_else(
            || palette_matches(query, &[]),
            |table| palette_matches(query, table.loaded_rows()),
        )
    }

    /// Recomputes the results when the query text changes, and shows them.
    pub(super) fn handle_palette(&mut self, cx: &mut Cx, actions: &Actions) {
        if let Some(text) = self.ui.text_input(cx, ids!(palette_input)).changed(actions) {
            self.sync_palette_query(cx, &text);
        }
        let clicked = PALETTE_SLOTS
            .iter()
            .enumerate()
            .find_map(|(slot, ids)| self.ui.button(cx, ids.row).clicked(actions).then_some(slot));
        if let Some(slot) = clicked
            && let Some(item) = self.palette_items.get(slot).cloned()
        {
            self.run_palette_item(cx, item);
        }
    }

    /// Matches `query` if it differs from the last one matched. The input's text
    /// is read again before a key acts, so a result never lags the typed query.
    fn sync_palette_query(&mut self, cx: &mut Cx, query: &str) {
        if query == self.palette_query {
            return;
        }
        self.palette_items = self.palette_items_for(cx, query);
        self.palette_query = query.to_owned();
        self.palette_cursor = 0;
        self.render_palette(cx);
    }

    /// Writes the results into the rows, hides the spare slots, picks each row's glyph by its
    /// kind and highlights the cursor.
    fn render_palette(&self, cx: &mut Cx) {
        for (slot, ids) in PALETTE_SLOTS.iter().enumerate() {
            let item = self.palette_items.get(slot);
            self.ui.widget(cx, ids.slot).set_visible(cx, item.is_some());
            if let Some(item) = item {
                let button = self.ui.button(cx, ids.row);
                button.set_text(cx, &item.label());
                paint_row(cx, button, slot == self.palette_cursor);
                self.ui
                    .label(cx, ids.category)
                    .set_text(cx, item.category());
                let is_action = matches!(item, PaletteItem::Action(_));
                let action_icon = self.ui.widget(cx, ids.action_icon);
                let resource_icon = self.ui.widget(cx, ids.resource_icon);
                action_icon.set_visible(cx, is_action);
                resource_icon.set_visible(cx, !is_action);
                // The glyph is muted, or accent on the highlighted row.
                let selected = slot == self.palette_cursor;
                let mut glyph = if is_action {
                    action_icon
                } else {
                    resource_icon
                };
                if selected {
                    script_apply_eval!(cx, glyph, {draw_icon +: {color: mod.tokens.accent}});
                } else {
                    script_apply_eval!(cx, glyph, {draw_icon +: {color: mod.tokens.text_muted}});
                }
            }
        }
        let hint = if self.palette_items.is_empty() {
            "No matches"
        } else {
            "Enter runs · ↑ ↓ moves · Esc closes"
        };
        self.ui.label(cx, ids!(palette_hint)).set_text(cx, hint);
    }

    /// Keys while the palette is open. It owns the arrows, Enter and Escape, and
    /// typing goes to its input, so none of them reach the table.
    pub(super) fn handle_palette_key(&mut self, cx: &mut Cx, key: KeyCode) {
        let text = self.ui.text_input(cx, ids!(palette_input)).text();
        self.sync_palette_query(cx, &text);
        match key {
            KeyCode::Escape => self.close_command_palette(cx),
            KeyCode::ArrowDown => self.step_palette_cursor(cx, true),
            KeyCode::ArrowUp => self.step_palette_cursor(cx, false),
            KeyCode::Backspace => self.backspace_palette_query(cx),
            KeyCode::ReturnKey | KeyCode::NumpadEnter => {
                if let Some(item) = self.palette_items.get(self.palette_cursor).cloned() {
                    self.run_palette_item(cx, item);
                }
            }
            _ => {}
        }
    }

    /// Moves the highlight one row, wrapping at either end.
    fn step_palette_cursor(&mut self, cx: &mut Cx, forward: bool) {
        let len = self.palette_items.len();
        if len == 0 {
            return;
        }
        self.palette_cursor = if forward {
            let next = self.palette_cursor.saturating_add(1);
            if next >= len { 0 } else { next }
        } else {
            self.palette_cursor
                .checked_sub(1)
                .unwrap_or(len.saturating_sub(1))
        };
        self.render_palette(cx);
    }

    /// Closes the palette, then runs the result.
    fn run_palette_item(&mut self, cx: &mut Cx, item: PaletteItem) {
        self.close_command_palette(cx);
        match item {
            PaletteItem::Action(action) => self.run_palette_action(cx, action),
            PaletteItem::Resource { index, id, .. } => {
                self.select_palette_resource(cx, index, &id);
            }
        }
    }

    /// Runs an action through the same handlers its control uses.
    fn run_palette_action(&mut self, cx: &mut Cx, action: PaletteAction) {
        match action {
            PaletteAction::GoInventory => self.set_view_mode(cx, ViewMode::Table),
            PaletteAction::GoEstate => self.set_view_mode(cx, ViewMode::Estate),
            PaletteAction::GoOverview => self.set_view_mode(cx, ViewMode::Overview),
            PaletteAction::GoOntology => self.set_view_mode(cx, ViewMode::Ontology),
            PaletteAction::GoCollectionStatus => self.set_view_mode(cx, ViewMode::Fleet),
            PaletteAction::GoSavedViews => self.set_view_mode(cx, ViewMode::Saved),
            PaletteAction::Refresh => self.request_page(cx),
            PaletteAction::ToggleReduceMotion => {
                let reduced = !self.reduced_motion;
                self.apply_reduced_motion(cx, reduced);
                self.ui
                    .check_box(cx, ids!(motion_toggle))
                    .set_active(cx, reduced, Animate::No);
            }
            PaletteAction::ClearFilters => self.reset_filters(cx),
            PaletteAction::ExportCsv => self.export_table_csv(cx),
            PaletteAction::FitMap => self.fit_active_map(cx),
        }
    }

    /// Fits the map on screen: the estate map or the relationship canvas. Any
    /// other view has no map to fit.
    fn fit_active_map(&mut self, cx: &mut Cx) {
        match self.view_mode {
            ViewMode::Estate => {
                if let Some(mut map) = self
                    .ui
                    .widget(cx, ids!(estate_canvas))
                    .borrow_mut::<EstateMap>()
                {
                    map.fit(cx);
                }
            }
            ViewMode::Graph => {
                if let Some(mut dag) = self.ui.widget(cx, ids!(dag)).borrow_mut::<DagView>() {
                    dag.fit_graph(cx);
                }
            }
            _ => {}
        }
    }

    /// Selects a loaded resource in Inventory and scrolls it into view. The row
    /// is found by its index, or by its id if the rows have moved since the
    /// result was listed.
    fn select_palette_resource(&mut self, cx: &mut Cx, index: usize, id: &str) {
        let row = self.table(cx).borrow::<ResourceTable>().and_then(|table| {
            let rows = table.loaded_rows();
            rows.get(index)
                .filter(|row| row.id == id)
                .or_else(|| rows.iter().find(|row| row.id == id))
                .cloned()
        });
        let Some(row) = row else {
            return;
        };
        if self.view_mode != ViewMode::Table {
            self.set_view_mode(cx, ViewMode::Table);
        }
        let key = row.key.clone();
        if self.display_position(cx, &key).is_none() {
            // A CHANGED window can hide a loaded row, so widen it to show the row.
            self.set_changed_within(cx, ChangedWithin::Any);
        }
        self.request_selection(cx, row);
        if let Some(position) = self.display_position(cx, &key)
            && let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>()
        {
            table.record_selected_visible_index(position);
            table.scroll_selection_into_view(cx, position, self.reduced_motion);
        }
    }

    fn display_position(&self, cx: &mut Cx, key: &str) -> Option<usize> {
        self.table(cx)
            .borrow::<ResourceTable>()
            .and_then(|table| table.display_position(key))
    }

    fn palette_input_focused(&self, cx: &mut Cx) -> bool {
        self.ui.widget(cx, ids!(palette_input)).key_focus(cx)
    }

    /// Appends typed text while the palette is open and its input lacks the
    /// keyboard, so keystrokes sent right after it opens are not lost. Once the
    /// input has focus it takes the text itself and this does nothing.
    pub(super) fn buffer_palette_text(&mut self, cx: &mut Cx, typed: &str) {
        if !app_applies_typing(self.palette_open(cx), self.palette_input_focused(cx)) {
            return;
        }
        let mut query = self.ui.text_input(cx, ids!(palette_input)).text();
        query.push_str(typed);
        self.set_palette_query(cx, &query);
    }

    /// Removes the last character while the app owns typing (see `buffer_palette_text`).
    fn backspace_palette_query(&mut self, cx: &mut Cx) {
        if !app_applies_typing(self.palette_open(cx), self.palette_input_focused(cx)) {
            return;
        }
        let mut query = self.ui.text_input(cx, ids!(palette_input)).text();
        query.pop();
        self.set_palette_query(cx, &query);
    }

    fn set_palette_query(&mut self, cx: &mut Cx, query: &str) {
        self.ui
            .text_input(cx, ids!(palette_input))
            .set_text(cx, query);
        self.sync_palette_query(cx, query);
    }

    /// Gives the palette's input the keyboard. The modal hands its content the
    /// keyboard on the draw that first shows it, which can come after an earlier
    /// attempt, so the attempt is retried on the next draws until the input holds
    /// it. Nothing is retaken once the palette has closed.
    pub(super) fn settle_palette_focus(&mut self, cx: &mut Cx) {
        let open = self.palette_open(cx);
        if !retake_palette_focus(
            open,
            self.focus_palette_attempts,
            self.palette_input_focused(cx),
        ) {
            self.focus_palette_attempts = 0;
            return;
        }
        self.focus_palette_attempts = self.focus_palette_attempts.saturating_sub(1);
        if let Some(mut input) = self.ui.text_input(cx, ids!(palette_input)).borrow_mut() {
            input.take_key_focus(cx);
        }
        if self.focus_palette_attempts > 0 {
            self.ui.redraw(cx);
        }
    }
}

/// Paints a result row as the highlighted one or as a resting one.
fn paint_row(cx: &mut Cx, mut button: ButtonRef, selected: bool) {
    if selected {
        script_apply_eval!(cx, button, {
            draw_bg +: {color: #1b4352 border_color: #42d6c4}
            draw_text +: {color: #f3fbfa}
        });
    } else {
        script_apply_eval!(cx, button, {
            draw_bg +: {color: #0e2332 border_color: #0e2332}
            draw_text +: {color: #c5d6dc}
        });
    }
}
