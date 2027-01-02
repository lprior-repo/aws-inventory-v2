use super::{App, ChangedWithin, ResourceTable, ViewMode};
use crate::dag::estate::EstateMap;
use crate::dag::widget::DagView;
use crate::data::Facet;
use crate::palette::{
    MAX_ITEMS, PaletteAction, PaletteItem, app_applies_typing, palette_matches,
    retake_palette_focus,
};
use makepad_widgets::{
    Actions, Area, ButtonRef, ButtonWidgetRefExt, Cx, KeyCode, LabelWidgetRefExt, LiveId,
    ModalWidgetRefExt, ScriptApply, ScriptMod, TextInputWidgetRefExt, ids, script_apply_eval,
};

const PALETTE_FOCUS_ATTEMPTS: u8 = 8;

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
            self.open_command_palette(cx, None);
        }
    }

    pub(super) fn open_command_palette(&mut self, cx: &mut Cx, facet: Option<Facet>) {
        self.palette_facet = facet;
        let title = match facet {
            Some(Facet::Kind) if self.view_mode == ViewMode::Overview => "Other resource kinds",
            Some(Facet::Account) if self.view_mode == ViewMode::Overview => "Other accounts",
            Some(Facet::Region) if self.view_mode == ViewMode::Overview => "Other regions",
            Some(Facet::Account) => "Filter by account",
            Some(Facet::Kind) => "Filter by resource kind",
            Some(Facet::Region) => "Filter by region",
            None => "Commands and resources",
        };
        self.ui.label(cx, ids!(palette_heading)).set_text(cx, title);
        self.palette_query.clear();
        self.palette_cursor = 0;
        self.palette_items = self.palette_items_for(cx, "");
        self.ui.text_input(cx, ids!(palette_input)).set_text(cx, "");
        self.render_palette(cx);
        self.ui.modal(cx, ids!(palette)).open(cx);
        self.focus_palette_attempts = PALETTE_FOCUS_ATTEMPTS;
        self.ui.redraw(cx);
    }

    pub(super) fn close_command_palette(&mut self, cx: &mut Cx) {
        self.focus_palette_attempts = 0;
        self.palette_facet = None;
        self.palette_items.clear();
        self.palette_query.clear();
        cx.set_key_focus(Area::Empty);
        self.ui.modal(cx, ids!(palette)).close(cx);
    }

    fn palette_items_for(&self, cx: &mut Cx, query: &str) -> Vec<PaletteItem> {
        if let Some(facet) = self.palette_facet {
            let table_ref = self.table(cx);
            let Some(table) = table_ref.borrow::<ResourceTable>() else {
                return Vec::new();
            };
            let options = if self.view_mode == ViewMode::Overview {
                crate::overview::model::remaining(table.loaded_rows(), facet)
            } else {
                table.options(facet)
            };
            return facet_matches(facet, options, query);
        }
        self.table(cx).borrow::<ResourceTable>().map_or_else(
            || palette_matches(query, &[]),
            |table| palette_matches(query, table.loaded_rows()),
        )
    }

    pub(super) fn handle_palette(&mut self, cx: &mut Cx, actions: &Actions) {
        if let Some(text) = self.ui.text_input(cx, ids!(palette_input)).changed(actions) {
            self.sync_palette_query(cx, &text);
        }
        if self.ui.button(cx, ids!(palette_prev)).clicked(actions) {
            self.change_filter_page(cx, false);
            return;
        }
        if self.ui.button(cx, ids!(palette_next)).clicked(actions) {
            self.change_filter_page(cx, true);
            return;
        }
        let clicked = PALETTE_SLOTS
            .iter()
            .enumerate()
            .find_map(|(slot, ids)| self.ui.button(cx, ids.row).clicked(actions).then_some(slot));
        if let Some(slot) = clicked
            && let Some(item) = self
                .palette_items
                .get(self.palette_start().saturating_add(slot))
                .cloned()
        {
            self.run_palette_item(cx, item);
        }
    }

    fn sync_palette_query(&mut self, cx: &mut Cx, query: &str) {
        if query == self.palette_query {
            return;
        }
        self.palette_items = self.palette_items_for(cx, query);
        self.palette_query = query.to_owned();
        self.palette_cursor = 0;
        self.render_palette(cx);
    }

    fn palette_start(&self) -> usize {
        self.palette_cursor
            .saturating_sub(self.palette_cursor % MAX_ITEMS)
    }

    fn change_filter_page(&mut self, cx: &mut Cx, forward: bool) {
        let start = self.palette_start();
        let target = if forward {
            start.saturating_add(MAX_ITEMS)
        } else {
            start.saturating_sub(MAX_ITEMS)
        };
        if target < self.palette_items.len() {
            self.palette_cursor = target;
            self.focus_palette_attempts = PALETTE_FOCUS_ATTEMPTS;
            self.render_palette(cx);
        }
    }

    fn palette_facet_count(&self, cx: &mut Cx, item: &PaletteItem) -> Option<String> {
        let PaletteItem::Filter { facet, value, .. } = item else {
            return None;
        };
        let table_ref = self.table(cx);
        let table = table_ref.borrow::<ResourceTable>()?;
        let filter = table.filter();
        let active = match facet {
            Facet::Kind => filter.kind.is_some(),
            Facet::Account => filter.account.is_some(),
            Facet::Region => filter.region.is_some(),
        };
        if active || table.more_pending() || !table.can_drill() {
            return None;
        }
        table
            .facet_count(*facet, value)
            .map(cmdb_ui::naming::grouped)
    }

    fn render_palette(&self, cx: &mut Cx) {
        let start = self.palette_start();
        let total = self.palette_items.len();
        let end = start.saturating_add(MAX_ITEMS).min(total);
        for (id, enabled) in [
            (ids!(palette_prev), start > 0),
            (ids!(palette_next), end < total),
        ] {
            let button = self.ui.button(cx, id);
            button.set_visible(cx, total > MAX_ITEMS);
            button.set_enabled(cx, enabled);
        }
        for (slot, ids) in PALETTE_SLOTS.iter().enumerate() {
            let index = start.saturating_add(slot);
            let item = self.palette_items.get(index);
            self.ui.widget(cx, ids.slot).set_visible(cx, item.is_some());
            let Some(present_item) = item else {
                continue;
            };
            let button = self.ui.button(cx, ids.row);
            button.set_text(cx, &present_item.label());
            paint_row(cx, button, index == self.palette_cursor);
            let count = self.palette_facet_count(cx, present_item);
            self.ui.label(cx, ids.category).set_text(
                cx,
                count.as_deref().unwrap_or_else(|| present_item.category()),
            );
            let is_action = matches!(present_item, PaletteItem::Action(_));
            let action_icon = self.ui.widget(cx, ids.action_icon);
            let resource_icon = self.ui.widget(cx, ids.resource_icon);
            action_icon.set_visible(cx, is_action);
            resource_icon.set_visible(cx, !is_action);
            let selected = index == self.palette_cursor;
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
        let page;
        let hint = if self.palette_items.is_empty() {
            "No matches"
        } else if self.palette_facet.is_some() || total > MAX_ITEMS {
            page = format!(
                "{}–{end} of {total}  ·  ↑ ↓ Select  ·  Enter Apply  ·  Esc Close",
                start.saturating_add(1)
            );
            &page
        } else {
            "Enter runs · ↑ ↓ moves · Esc closes"
        };
        self.ui.label(cx, ids!(palette_hint)).set_text(cx, hint);
    }

    pub(super) fn handle_palette_key(&mut self, cx: &mut Cx, key: KeyCode) {
        let text = self.ui.text_input(cx, ids!(palette_input)).text();
        self.sync_palette_query(cx, &text);
        if matches!(key, KeyCode::Escape) {
            self.close_command_palette(cx);
            return;
        }
        if matches!(key, KeyCode::ArrowDown | KeyCode::ArrowUp) {
            self.step_palette_cursor(cx, matches!(key, KeyCode::ArrowDown));
            return;
        }
        if matches!(key, KeyCode::Backspace) {
            self.backspace_palette_query(cx);
            return;
        }
        if matches!(key, KeyCode::ReturnKey | KeyCode::NumpadEnter)
            && let Some(item) = self.palette_items.get(self.palette_cursor).cloned()
        {
            self.run_palette_item(cx, item);
        }
    }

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

    fn run_palette_item(&mut self, cx: &mut Cx, item: PaletteItem) {
        self.close_command_palette(cx);
        match item {
            PaletteItem::Action(action) => self.run_palette_action(cx, action),
            PaletteItem::Resource { key, .. } => self.select_palette_resource(cx, &key),
            PaletteItem::Filter { facet, value, .. } => {
                let mut filter = self.filter(cx);
                match facet {
                    Facet::Account => filter.account = Some(value),
                    Facet::Region => filter.region = Some(value),
                    Facet::Kind => filter.kind = Some(value),
                }
                self.open_inventory_filter(cx, filter);
            }
        }
    }

    pub(super) fn run_palette_action(&mut self, cx: &mut Cx, action: PaletteAction) {
        match action {
            PaletteAction::GoInventory => self.set_view_mode(cx, ViewMode::Table),
            PaletteAction::GoEstate => self.set_view_mode(cx, ViewMode::Estate),
            PaletteAction::GoOverview => self.set_view_mode(cx, ViewMode::Overview),
            PaletteAction::GoTags => self.set_view_mode(cx, ViewMode::Tags),
            PaletteAction::GoCost => self.set_view_mode(cx, ViewMode::Cost),
            PaletteAction::GoQuestions => self.set_view_mode(cx, ViewMode::Questions),
            PaletteAction::GoOntology => self.set_view_mode(cx, ViewMode::Ontology),
            PaletteAction::GoCollectionStatus => self.set_view_mode(cx, ViewMode::Fleet),
            PaletteAction::GoSavedViews => self.set_view_mode(cx, ViewMode::Saved),
            PaletteAction::Refresh => self.refresh_current_view(cx),
            PaletteAction::ToggleReduceMotion => {
                self.apply_reduced_motion(cx, !self.reduced_motion);
            }
            PaletteAction::ClearFilters => self.reset_filters(cx),
            PaletteAction::ExportCsv => {
                self.set_view_mode(cx, ViewMode::Table);
                self.export_table_csv(cx);
            }
            PaletteAction::FitMap => self.fit_active_map(cx),
            PaletteAction::OpenSql => {
                self.set_view_mode(cx, ViewMode::Table);
                if !self.sql_action.is_open() {
                    self.sql_action.toggle(cx, &self.ui);
                }
            }
        }
    }

    fn fit_active_map(&mut self, cx: &mut Cx) {
        match self.view_mode {
            ViewMode::Estate
            | ViewMode::Table
            | ViewMode::Overview
            | ViewMode::Tags
            | ViewMode::Cost
            | ViewMode::Questions
            | ViewMode::Fleet
            | ViewMode::Investigation
            | ViewMode::Saved => {
                self.set_view_mode(cx, ViewMode::Estate);
                if let Some(mut map) = self
                    .ui
                    .widget(cx, ids!(estate_canvas))
                    .borrow_mut::<EstateMap>()
                {
                    map.fit(cx);
                }
            }
            ViewMode::Graph | ViewMode::Ontology => {
                let path = if self.view_mode == ViewMode::Ontology {
                    ids!(ontology_canvas)
                } else {
                    ids!(dag)
                };
                if let Some(mut dag) = self.ui.widget(cx, path).borrow_mut::<DagView>() {
                    dag.fit_graph(cx);
                }
            }
        }
    }

    fn select_palette_resource(&mut self, cx: &mut Cx, key: &str) {
        let row = self.table(cx).borrow::<ResourceTable>().and_then(|table| {
            table
                .loaded_rows()
                .iter()
                .find(|row| row.key == key)
                .cloned()
        });
        let Some(present_row) = row else {
            return;
        };
        if self.view_mode == ViewMode::Graph && self.explore_active() {
            self.explore_seed_row(cx, present_row);
            return;
        }
        if self.view_mode == ViewMode::Estate && self.show_on_map(cx, key) {
            self.request_selection(cx, present_row);
            return;
        }
        self.set_view_mode(cx, ViewMode::Table);
        let key_copy = present_row.key.clone();
        if self.display_position(cx, &key_copy).is_none() {
            self.set_changed_within(cx, ChangedWithin::Any);
        }
        self.request_selection(cx, present_row);
        if let Some(position) = self.display_position(cx, &key_copy)
            && let Some(mut table) = self.table(cx).borrow_mut::<ResourceTable>()
        {
            table.record_selected_visible_index(position);
            table.scroll_selection_into_view(cx, position, self.reduced_motion);
        }
    }

    fn show_on_map(&self, cx: &mut Cx, key: &str) -> bool {
        self.ui
            .widget(cx, ids!(estate_canvas))
            .borrow_mut::<EstateMap>()
            .is_some_and(|mut map| map.show_key(cx, key))
    }

    fn display_position(&self, cx: &mut Cx, key: &str) -> Option<usize> {
        self.table(cx)
            .borrow::<ResourceTable>()
            .and_then(|table| table.display_position(key))
    }

    fn palette_input_focused(&self, cx: &mut Cx) -> bool {
        self.ui.widget(cx, ids!(palette_input)).key_focus(cx)
    }

    pub(super) fn buffer_palette_text(&mut self, cx: &mut Cx, typed: &str) {
        if !app_applies_typing(self.palette_open(cx), self.palette_input_focused(cx)) {
            return;
        }
        let mut query = self.ui.text_input(cx, ids!(palette_input)).text();
        query.push_str(typed);
        self.set_palette_query(cx, &query);
    }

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

fn facet_matches(facet: Facet, options: Vec<String>, query: &str) -> Vec<PaletteItem> {
    let trimmed_query = query.trim().to_lowercase();
    options
        .into_iter()
        .filter_map(|value| {
            let mut caption = String::new();
            if facet == Facet::Kind {
                cmdb_ui::naming::write_friendly_kind(&value, &mut caption);
            }
            if !trimmed_query.is_empty()
                && !caption.to_lowercase().contains(&trimmed_query)
                && !value.to_lowercase().contains(&trimmed_query)
            {
                return None;
            }
            if caption.is_empty() {
                caption.clone_from(&value);
            }
            Some(PaletteItem::Filter {
                facet,
                value,
                caption,
            })
        })
        .collect()
}

#[cfg(test)]
mod facet_tests {
    use super::*;

    #[test]
    fn all_options_are_reachable_and_use_original_identifiers() {
        let values: Vec<_> = (0..50)
            .map(|index| format!("AWS::EC2::Test{index}"))
            .collect();
        assert_eq!(facet_matches(Facet::Kind, values.clone(), "").len(), 50);
        let hits = facet_matches(Facet::Kind, values, "ec2::TEST47");
        assert!(matches!(&hits[..],[PaletteItem::Filter{value,..}] if value=="AWS::EC2::Test47"));
    }

    #[test]
    fn friendly_labels_are_searchable() {
        let hits = facet_matches(
            Facet::Kind,
            vec!["AWS::IAM::ManagedPolicy".to_owned()],
            "managed policy",
        );
        assert_eq!(hits.len(), 1);
    }
}
