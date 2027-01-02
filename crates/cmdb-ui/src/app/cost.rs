use super::{App, Filter, ViewMode};
use crate::cost::{CostPanel, model::CostReport};
use makepad_widgets::{Actions, Area, Cx, KeyCode, LiveId, TextInputWidgetRefExt, ids};

impl App {
    fn with_cost_panel<T>(
        &self,
        cx: &mut Cx,
        act: impl FnOnce(&mut CostPanel, &mut Cx) -> T,
    ) -> Option<T> {
        self.ui
            .widget(cx, ids!(cost_panel))
            .borrow_mut::<CostPanel>()
            .map(|mut panel| act(&mut panel, cx))
    }

    pub(super) fn activate_cost(&mut self, cx: &mut Cx) {
        if self.with_cost_panel(cx, |panel, _| panel.needs_report()) == Some(true) {
            self.start_cost_checks(cx);
        }
    }

    pub(super) fn refresh_cost(&mut self, cx: &mut Cx) {
        if self.view_mode == ViewMode::Cost {
            self.start_cost_checks(cx);
        } else {
            self.with_cost_panel(cx, CostPanel::start_loading);
        }
    }

    fn start_cost_checks(&mut self, cx: &mut Cx) {
        self.with_cost_panel(cx, CostPanel::start_loading);
        let started = match self.worker.as_ref() {
            Some(worker) => worker.waste().map_err(String::from),
            None => Err("the database is not connected yet".to_owned()),
        };
        if let Err(error) = started {
            self.apply_cost_report(cx, Err(error));
        }
    }

    pub(super) fn apply_cost_report(&mut self, cx: &mut Cx, report: Result<CostReport, String>) {
        self.with_cost_panel(cx, |panel, panel_cx| {
            panel.set_report(
                panel_cx,
                report.map_err(|error| format!("Couldn't run the cost checks · {error}")),
            );
        });
    }

    pub(super) fn handle_cost_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let resource = self
            .with_cost_panel(cx, |panel, panel_cx| {
                panel.handle_actions(panel_cx, actions)
            })
            .flatten();
        if let Some(key) = resource {
            let class = self.filter(cx).class;
            self.open_inventory_filter(
                cx,
                Filter {
                    class,
                    account: Some(key.account.as_str().to_owned()),
                    region: Some(key.region.as_str().to_owned()),
                    kind: Some(key.kind.as_str().to_owned()),
                    query: format!("id={}", key.id.as_str()),
                    ..Filter::default()
                },
            );
        }
    }

    pub(super) fn handle_cost_key(&mut self, cx: &mut Cx, code: KeyCode, command: bool) {
        if code == KeyCode::KeyF && command {
            if let Some(mut input) = self.ui.text_input(cx, ids!(find_cost_check)).borrow_mut() {
                input.take_key_focus(cx);
                input.select_all(cx);
            }
        } else if code == KeyCode::Escape {
            self.with_cost_panel(cx, CostPanel::clear_search);
            cx.set_key_focus(Area::Empty);
        }
    }
}
