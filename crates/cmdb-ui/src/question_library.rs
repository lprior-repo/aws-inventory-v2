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
            Some(slot) => *slot = entry,
            None => self.entries.push(entry),
        }
        self.refresh(cx);
    }

    pub(crate) fn fail_selected(&mut self, cx: &mut Cx, error: String) {
        if let Some(entry) = self
            .selected
            .and_then(|selected| self.entries.get_mut(selected))
        {
            entry.fail(error);
        }
        self.refresh(cx);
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

    fn refresh(&mut self, cx: &mut Cx) {
        self.generation = self.generation.wrapping_add(1);
        let query = self.view.text_input(cx, ids!(find_question)).text();
        self.matches = matching(&self.entries, &query, self.filter);
        self.write_figures(cx);
        for (state, id) in FILTERS {
            let count = matching(&self.entries, &query, state).len();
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
        if let Some(selected) = self.selected {
            if let Some(entry) = self.entries.get(selected) {
                self.view
                    .label(cx, ids!(question_detail))
                    .set_text(cx, &entry.detail());
                self.view
                    .widget(cx, ids!(question_detail))
                    .set_visible(cx, true);
            }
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
            item.label(cx, ids!(question_rows_count)).set_text(
                cx,
                &entry
                    .answer
                    .as_ref()
                    .map_or_else(|| "—".to_owned(), |answer| number(answer.row_count())),
            );
            let button = item.widget(cx, ids!(question_open));
            button.set_action_data((self.generation, position));
            item.draw_all_unscoped(cx);
        }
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
