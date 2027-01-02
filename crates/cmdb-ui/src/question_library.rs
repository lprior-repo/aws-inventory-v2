use cmdb_ui::naming::grouped;
use inventory_assessment::query::library::{Question, Subject};
use makepad_widgets::{
    Actions, Apply, Area, ButtonAction, ButtonWidgetExt, Cx, Cx2d, DVec2, DrawStep, DrawStepApi,
    Event, LabelWidgetExt, LabelWidgetRefExt, LiveId, PortalList, PortalListWidgetExt,
    PortalListWidgetRefExt, Scope, Script, ScriptApply, ScriptDeriveMarker, ScriptHook, ScriptNew,
    ScriptObject, ScriptTypeId, ScriptTypeProps, ScriptValue, ScriptVm, ScriptVmCx,
    TextInputWidgetExt, Vec2d, View, Walk, Widget, WidgetActionsApi, WidgetNode, WidgetRef,
    WidgetRegister, WidgetUid, id, ids, live_id, register_widget, script_proto_build_c,
    script_proto_inner, script_type_check_c,
};
use model::{Entry, State, catalog, counts, matching};

pub(crate) mod model;
mod ui;
pub use ui::script_mod;

const FILTERS: [(Option<State>, &[LiveId]); 4] = [
    (None, ids!(question_all)),
    (Some(State::Answered), ids!(question_answered)),
    (Some(State::NotAssessed), ids!(question_not_assessed)),
    (Some(State::Failed), ids!(question_failed)),
];

#[derive(Script, ScriptHook, Widget)]
pub struct QuestionPanel {
    #[deref]
    view: View,
    #[rust]
    entries: Vec<Entry>,
    #[rust]
    matches: Vec<usize>,
    #[rust]
    filter: Option<State>,
    #[rust]
    selected: Option<usize>,
    #[rust]
    generation: u64,
}

impl QuestionPanel {
    pub(crate) fn needs_catalog(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn load_catalog(&mut self, cx: &mut Cx) {
        self.entries = catalog();
        self.refresh(cx);
    }

    pub(crate) fn set_entry(&mut self, cx: &mut Cx, entry: Entry) {
        match self
            .entries
            .iter_mut()
            .find(|present| present.subject == entry.subject && present.question == entry.question)
        {
            Some(slot) => {
                if replace_if_newer(slot.generation, entry.generation) {
                    *slot = entry;
                }
            }
            None => self.entries.push(entry),
        }
        self.refresh(cx);
    }

    fn tab_counts(entries: &[Entry], matches: &[usize]) -> [usize; 4] {
        let mut counts = [0_usize; 4];
        for &index in matches {
            if let Some(entry) = entries.get(index) {
                counts[0] += 1;
                counts[match entry.state {
                    State::Answered => 1,
                    State::NotAssessed => 2,
                    State::Failed => 3,
                }] += 1;
            }
        }
        counts
    }

    fn write_figures(&self, cx: &mut Cx) {
        let counts = counts(&self.entries);
        let figures = [
            (ids!(question_total), Some(counts.total)),
            (ids!(question_answered_count), Some(counts.answered)),
            (ids!(question_rows), Some(counts.rows)),
        ];
        for (id, value) in figures {
            self.view
                .label(cx, id)
                .set_text(cx, &value.map_or_else(|| "—".to_owned(), number));
        }
    }

    fn selected_entry_index(selected: Option<usize>, len: usize) -> Option<usize> {
        selected.filter(|index| *index < len)
    }

    fn selected_entry(&self) -> Option<&Entry> {
        Self::selected_entry_index(self.selected, self.entries.len())
            .and_then(|index| self.entries.get(index))
    }

    fn refresh(&mut self, cx: &mut Cx) {
        self.generation = self.generation.wrapping_add(1);
        let query = self.view.text_input(cx, ids!(find_question)).text();
        self.matches = matching(&self.entries, &query, self.filter);
        let tab_counts = Self::tab_counts(&self.entries, &self.matches);
        self.write_figures(cx);
        for (state, id) in FILTERS {
            let count = tab_counts[state.map_or(0, |s| match s { State::Answered => 1, State::NotAssessed => 2, State::Failed => 3 })];
            let tab = self.view.button(cx, id);
            tab.set_text(
                cx,
                &format!(
                    "{}  {}",
                    state.map_or_else(|| "All".to_owned(), |state| state.label().to_owned()),
                    number(count)
                ),
            );
            crate::chrome::style_scope_chip(cx, tab, self.filter == state);
        }
        let empty = self.matches.is_empty();
        self.view
            .widget(cx, ids!(question_table))
            .set_visible(cx, !empty);
        let message = self.view.label(cx, ids!(question_empty));
        message.set_visible(cx, empty);
        if empty {
            message.set_text(
                cx,
                if self.entries.is_empty() {
                    "Loading the question library…"
                } else if query.trim().is_empty() {
                    "No questions match"
                } else {
                    "No matches"
                },
            );
        }
        if let Some(entry) = self.selected_entry() {
                self.view
                    .label(cx, ids!(question_detail))
                    .set_text(cx, &entry.detail());
                self.view
                    .widget(cx, ids!(question_detail))
                    .set_visible(cx, true);
        } else {
            self.view
                .widget(cx, ids!(question_detail))
                .set_visible(cx, false);
        }
        let list = self.view.portal_list(cx, ids!(question_list));
        list.stop_scrolling();
        list.set_first_id_and_scroll(0, 0.0);
        self.view.redraw(cx);
    }

    pub(crate) fn clear_search(&mut self, cx: &mut Cx) {
        self.view.text_input(cx, ids!(find_question)).set_text(cx, "");
        self.refresh(cx);
    }

    pub(crate) fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) -> Option<(Subject, Question)> {
        for (state, id) in FILTERS {
            if self.view.button(cx, id).clicked(actions) {
                self.filter = state;
                self.refresh(cx);
                return None;
            }
        }
        if self.view.text_input(cx, ids!(find_question)).changed(actions).is_some() {
            self.refresh(cx);
        }
        let list = self.view.portal_list(cx, ids!(question_list));
        for (position, item) in list.items_with_actions(actions) {
            let button = item.widget(cx, ids!(question_open));
            let Some(click) = actions.find_widget_action(button.widget_uid()) else {
                continue;
            };
            if matches!(click.cast(), ButtonAction::Clicked(_))
                && click.data.as_ref()?.downcast_ref::<(u64, usize)>()?
                    == &(self.generation, position)
                && list.drawn_slot(position).is_some()
            {
                self.selected = self.matches.get(position).copied();
                self.refresh(cx);
                return self.selected.and_then(|index| {
                    self.entries.get(index).map(|entry| (entry.subject, entry.question))
                });
            }
        }
        None
    }

    fn entry(&self, position: usize) -> Option<&Entry> {
        self.entries.get(*self.matches.get(position)?)
    }

    fn draw_rows(&self, cx: &mut Cx2d, list: &mut PortalList) {
        while let Some(position) = list.next_visible_item(cx) {
            let Some(entry) = self.entry(position) else {
                continue;
            };
            let item = list.item(cx, position, id!(QuestionRow));
            item.label(cx, ids!(question_title)).set_text(cx, &entry.title);
            item.label(cx, ids!(question_subject)).set_text(cx, &entry.subject_label);
            item.label(cx, ids!(question_id)).set_text(cx, &entry.id);
            item.label(cx, ids!(question_state)).set_text(cx, entry.state.label());
            let rows_text = if entry.state == State::Answered {
                entry.answer.as_ref().map_or_else(|| "—".to_owned(), |answer| row_count_text(answer.row_count()))
            } else {
                "—".to_owned()
            };
            item.label(cx, ids!(question_rows_count)).set_text(cx, &rows_text);
            let button = item.widget(cx, ids!(question_open));
            button.set_action_data((self.generation, position));
            item.draw_all_unscoped(cx);
        }
    }
}

pub(crate) fn replace_if_newer(slot_generation: u64, entry_generation: u64) -> bool {
    entry_generation > slot_generation
}

fn row_count_text(count: usize) -> String {
    if count == 1 {
        "1 row".to_owned()
    } else {
        format!("{} rows", number(count))
    }
}

fn number(value: usize) -> String {
    grouped(u64::try_from(value).unwrap_or(u64::MAX))
}

impl Widget for QuestionPanel {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            let portal = step.as_portal_list();
            let Some(mut list) = portal.borrow_mut() else {
                continue;
            };
            list.set_item_range(cx, 0, self.matches.len());
            self.draw_rows(cx, &mut list);
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}

#[cfg(test)]
mod tests {
    use super::{QuestionPanel, replace_if_newer, row_count_text};

    #[test]
    fn older_entry_loses_to_current_slot() {
        assert!(!replace_if_newer(5, 3));
        assert!(!replace_if_newer(5, 5));
    }

    #[test]
    fn newer_entry_wins_over_current_slot() {
        assert!(replace_if_newer(3, 5));
        assert!(replace_if_newer(0, 1));
    }

    #[test]
    fn rerun_with_higher_revision_wins() {
        assert!(replace_if_newer(1, 2));
    }

    #[test]
    fn selected_entry_uses_entry_index_not_position() {
        assert_eq!(QuestionPanel::selected_entry_index(Some(2), 3), Some(2));
        assert_eq!(QuestionPanel::selected_entry_index(Some(1), 3), Some(1));
        assert_eq!(QuestionPanel::selected_entry_index(Some(3), 3), None);
        assert_eq!(QuestionPanel::selected_entry_index(None, 3), None);
    }

    fn row_count_text_uses_singular_for_one() {
        assert_eq!(row_count_text(1), "1 row");
        assert_eq!(row_count_text(2), "2 rows");
        assert_eq!(row_count_text(0), "0 rows");
    }
}
