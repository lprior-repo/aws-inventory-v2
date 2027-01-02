use super::App;
use crate::question_library::{QuestionPanel, model::{Entry, from_reason}};
use inventory_assessment::query::library::capture_decision::Reason;
use inventory_assessment::query::library::{Question, Subject};
use makepad_widgets::{Cx, LiveId, TextInputWidgetRefExt, ids};

impl App {
    fn with_question_panel<T>(
        &self,
        cx: &mut Cx,
        act: impl FnOnce(&mut QuestionPanel, &mut Cx) -> T,
    ) -> Option<T> {
        self.ui
            .widget(cx, ids!(question_panel))
            .borrow_mut::<QuestionPanel>()
            .map(|mut panel| act(&mut panel, cx))
    }

    pub(super) fn activate_questions(&mut self, cx: &mut Cx) {
        if self.with_question_panel(cx, |panel, _| panel.needs_catalog()) == Some(true) {
            self.with_question_panel(cx, QuestionPanel::load_catalog);
        }
    }

    pub(super) fn apply_question_entry(&mut self, cx: &mut Cx, entry: Entry) {
        self.with_question_panel(cx, |panel, panel_cx| panel.set_entry(panel_cx, entry));
    }

    pub(super) fn apply_question_error(&mut self, cx: &mut Cx, entry: Entry) {
        self.with_question_panel(cx, |panel, panel_cx| panel.set_entry(panel_cx, entry));
    }

    pub(super) fn handle_question_actions(&mut self, cx: &mut Cx, actions: &makepad_widgets::Actions) {
        let selected = self
            .with_question_panel(cx, |panel, panel_cx| {
                panel.handle_actions(panel_cx, actions)
            })
            .flatten();
        if let Some((subject, question)) = selected {
            self.start_question(cx, subject, question);
        }
    }

    fn start_question(
        &mut self,
        cx: &mut Cx,
        subject: Subject,
        question: Question,
    ) {
        let started = match self.worker.as_ref() {
            Some(worker) => worker
                .library_question(subject, question)
                .map_err(String::from),
            None => Err("the database is not connected yet".to_owned()),
        };
        if let Err(error) = started {
            let mut entry = from_reason(subject, question, Reason::DbUnavailable);
            entry.missing = error;
            self.apply_question_error(cx, entry);
        }
    }

    pub(super) fn handle_question_key(&mut self, cx: &mut Cx, code: makepad_widgets::KeyCode, command: bool) {
        if code == makepad_widgets::KeyCode::KeyF && command {
            if let Some(mut input) = self.ui.text_input(cx, ids!(find_question)).borrow_mut() {
                input.take_key_focus(cx);
                input.select_all(cx);
            }
        } else if code == makepad_widgets::KeyCode::Escape {
            self.with_question_panel(cx, QuestionPanel::clear_search);
            cx.set_key_focus(makepad_widgets::Area::Empty);
        }
    }
}
