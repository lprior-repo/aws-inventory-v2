use cmdb_ui::naming::{grouped, items};
use inventory_core::inventory::ResourceKey;
use makepad_widgets::{
    Actions, Apply, Area, ButtonAction, ButtonWidgetExt, Cx, Cx2d, DVec2, DrawStep, DrawStepApi,
    Event, LabelWidgetExt, LabelWidgetRefExt, LiveId, PortalList, PortalListWidgetExt,
    PortalListWidgetRefExt, Scope, Script, ScriptApply, ScriptDeriveMarker, ScriptHook, ScriptNew,
    ScriptObject, ScriptTypeId, ScriptTypeProps, ScriptValue, ScriptVm, ScriptVmCx,
    TextInputWidgetExt, Vec2d, View, Walk, Widget, WidgetActionsApi, WidgetNode, WidgetRef,
    WidgetRegister, WidgetUid, id, ids, live_id, register_widget, script_proto_build_c,
    script_proto_inner, script_type_check_c,
};
use model::{CostReport, Counts, State, matching};

pub(crate) mod model;
mod ui;
pub use ui::script_mod;

const FILTERS: [(State, &[LiveId]); 3] = [
    (State::Finding, ids!(cost_findings)),
    (State::NoFinding, ids!(cost_passed)),
    (State::NotAssessed, ids!(cost_not_assessed)),
];

#[derive(Script, ScriptHook, Widget)]
pub struct CostPanel {
    #[deref]
    view: View,
    #[rust]
    report: Option<Result<CostReport, String>>,
    #[rust]
    matches: Vec<usize>,
    #[rust(State::Finding)]
    state: State,
    #[rust]
    generation: u64,
}

impl CostPanel {
    pub(crate) fn needs_report(&self) -> bool {
        self.report.is_none()
    }

    pub(crate) fn start_loading(&mut self, cx: &mut Cx) {
        self.report = None;
        self.refresh(cx);
    }

    pub(crate) fn set_report(&mut self, cx: &mut Cx, report: Result<CostReport, String>) {
        self.report = Some(report);
        self.refresh(cx);
    }

    fn write_figures(&self, cx: &mut Cx) {
        let counts = match &self.report {
            Some(Ok(report)) => Some(&report.counts),
            Some(Err(_)) | None => None,
        };
        let ran = counts.map(|counts| counts.ran);
        let figures = [
            (ids!(cost_savings), counts.and_then(Counts::savings)),
            (
                ids!(cost_finding_count),
                counts
                    .filter(|_| ran != Some(0))
                    .map(|counts| number(counts.findings)),
            ),
            (
                ids!(cost_checks_run),
                counts
                    .zip(ran)
                    .map(|(counts, done)| format!("{} of {}", number(done), number(counts.checks))),
            ),
        ];
        for (id, value) in figures {
            self.view
                .label(cx, id)
                .set_text(cx, value.as_deref().unwrap_or("—"));
        }
    }

    fn empty_message(&self, searching: bool) -> String {
        let report = match &self.report {
            None => return "Running cost checks…".to_owned(),
            Some(Err(error)) => return error.clone(),
            Some(Ok(report)) => report,
        };
        if searching {
            return "No matches".to_owned();
        }
        report_empty_message(report, self.state)
    }

    fn refresh(&mut self, cx: &mut Cx) {
        self.generation = self.generation.wrapping_add(1);
        let query = self.view.text_input(cx, ids!(find_cost_check)).text();
        self.matches = match &self.report {
            Some(Ok(report)) => matching(&report.entries, &query, Some(self.state)),
            Some(Err(_)) | None => Vec::new(),
        };
        self.write_figures(cx);
        for (state, id) in FILTERS {
            let count = match &self.report {
                Some(Ok(report)) => matching(&report.entries, &query, Some(state)).len(),
                Some(Err(_)) | None => 0,
            };
            let tab = self.view.button(cx, id);
            tab.set_text(cx, &format!("{}  {}", state.label(), number(count)));
            crate::chrome::style_scope_chip(cx, tab, self.state == state);
        }
        let empty = self.matches.is_empty();
        self.view
            .widget(cx, ids!(cost_table))
            .set_visible(cx, !empty);
        self.view
            .widget(cx, ids!(cost_empty_box))
            .set_visible(cx, empty);
        let searching = !query.trim().is_empty();
        if empty {
            self.view
                .label(cx, ids!(cost_empty))
                .set_text(cx, &self.empty_message(searching));
        }
        let show_not_checked = empty
            && !searching
            && self.state != State::NotAssessed
            && self.report.as_ref().is_some_and(|report| {
                report
                    .as_ref()
                    .is_ok_and(|report| report.counts.not_assessed > 0)
            });
        self.view
            .button(cx, ids!(cost_empty_action))
            .set_visible(cx, show_not_checked);
        let list = self.view.portal_list(cx, ids!(cost_list));
        list.stop_scrolling();
        list.set_first_id_and_scroll(0, 0.0);
        self.view.redraw(cx);
    }

    pub(crate) fn clear_search(&mut self, cx: &mut Cx) {
        self.view
            .text_input(cx, ids!(find_cost_check))
            .set_text(cx, "");
        self.refresh(cx);
    }

    pub(crate) fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) -> Option<ResourceKey> {
        if self
            .view
            .button(cx, ids!(cost_empty_action))
            .clicked(actions)
        {
            self.state = State::NotAssessed;
            self.refresh(cx);
            return None;
        }
        for (state, id) in FILTERS {
            if self.view.button(cx, id).clicked(actions) {
                self.state = state;
                self.refresh(cx);
                return None;
            }
        }
        if self
            .view
            .text_input(cx, ids!(find_cost_check))
            .changed(actions)
            .is_some()
        {
            self.refresh(cx);
        }
        let list = self.view.portal_list(cx, ids!(cost_list));
        for (position, item) in list.items_with_actions(actions) {
            let button = item.widget(cx, ids!(view_cost_resource));
            let Some(click) = actions.find_widget_action(button.widget_uid()) else {
                continue;
            };
            if matches!(click.cast(), ButtonAction::Clicked(_))
                && click.data.as_ref()?.downcast_ref::<(u64, usize)>()?
                    == &(self.generation, position)
                && list.drawn_slot(position).is_some()
            {
                return self.entry(position)?.resource.clone();
            }
        }
        None
    }

    fn entry(&self, position: usize) -> Option<&model::Entry> {
        let Some(Ok(report)) = &self.report else {
            return None;
        };
        report.entries.get(*self.matches.get(position)?)
    }

    fn draw_rows(&self, cx: &mut Cx2d, list: &mut PortalList) {
        while let Some(position) = list.next_visible_item(cx) {
            let Some(entry) = self.entry(position) else {
                continue;
            };
            let item = list.item(cx, position, id!(CostRow));
            item.label(cx, ids!(cost_title)).set_text(cx, &entry.title);
            item.label(cx, ids!(cost_area)).set_text(cx, &entry.area);
            let resource = item.label(cx, ids!(cost_resource));
            resource.set_visible(cx, entry.resource.is_some());
            if let Some(key) = &entry.resource {
                resource.set_text(
                    cx,
                    &format!(
                        "{} · {} · {}",
                        key.id.as_str(),
                        key.account.as_str(),
                        key.region.as_str()
                    ),
                );
            }
            item.label(cx, ids!(cost_detail))
                .set_text(cx, &entry.detail);
            item.label(cx, ids!(cost_amount))
                .set_text(cx, &entry.amount);
            item.widget(cx, ids!(cost_finding_tail))
                .set_visible(cx, entry.state == State::Finding);
            let button = item.widget(cx, ids!(view_cost_resource));
            button.set_visible(cx, entry.resource.is_some());
            button.set_action_data((self.generation, position));
            item.draw_all_unscoped(cx);
        }
    }
}

fn report_empty_message(report: &CostReport, state: State) -> String {
    let missed = report.counts.not_assessed;
    let ran = report.counts.ran;
    let reason = report.not_assessed_reason();
    match state {
        State::Finding if missed == 1 && ran == 0 => {
            format!("No findings yet. The only check could not run. {reason}")
        }
        State::Finding if missed > 0 && ran == 0 => format!(
            "No findings yet. None of the {} checks ran.",
            number(missed)
        ),
        State::Finding if missed > 0 => format!(
            "No findings from the {} that ran. {}. The Not checked tab lists the reasons.",
            items(ran, "check", "checks"),
            need_more_data(missed)
        ),
        State::Finding if ran == 0 => "No checks ran.".to_owned(),
        State::Finding if ran == 1 => "No findings from the 1 check that ran.".to_owned(),
        State::Finding => format!(
            "No findings from any of the {} checks that ran.",
            number(ran)
        ),
        State::NoFinding if missed == 1 => format!("No checks have passed yet. {reason}"),
        State::NoFinding if missed > 0 => format!(
            "No checks have passed yet. {}. The Not checked tab lists the reasons.",
            need_more_data(missed)
        ),
        State::NoFinding => "No checks have passed".to_owned(),
        State::NotAssessed if missed == 0 => "Every check ran".to_owned(),
        State::NotAssessed if missed == 1 => format!("1 check needs more data. {reason}"),
        State::NotAssessed => format!(
            "{}. The Not checked tab lists the reasons.",
            need_more_data(missed)
        ),
    }
}

fn need_more_data(missed: usize) -> String {
    format!(
        "{} {} more data",
        items(missed, "check", "checks"),
        if missed == 1 { "needs" } else { "need" }
    )
}
fn number(value: usize) -> String {
    grouped(u64::try_from(value).unwrap_or(u64::MAX))
}

impl Widget for CostPanel {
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
    use super::{State, model::build_report, report_empty_message};
    use inventory_assessment::waste::registry::{Assessment, CHECKS, Disposition};

    #[test]
    fn findings_empty_message_uses_actual_checks_run() -> Result<(), &'static str> {
        let check = CHECKS.first().ok_or("no registered checks")?;
        let row = |disposition| Assessment {
            check,
            item: None,
            disposition,
        };
        let partial = build_report(&[
            row(Disposition::NoFinding),
            row(Disposition::NotAssessed("tags")),
        ]);
        assert_eq!(partial.counts.ran, 1);
        assert_eq!(partial.counts.not_assessed, 1);
        assert_eq!(
            report_empty_message(&partial, State::Finding),
            "No findings from the 1 check that ran. 1 check needs more data. The Not checked tab lists the reasons."
        );

        let missing = build_report(&[row(Disposition::NotAssessed("tags"))]);
        assert_eq!(
            report_empty_message(&missing, State::Finding),
            "No findings yet. The only check could not run. Not checked: tags (1)."
        );

        let clear = build_report(&[row(Disposition::NoFinding)]);
        assert_eq!(
            report_empty_message(&clear, State::Finding),
            "No findings from the 1 check that ran."
        );
        assert_eq!(
            report_empty_message(&missing, State::NotAssessed),
            "1 check needs more data. Not checked: tags (1)."
        );
        Ok(())
    }

    #[test]
    fn findings_empty_message_is_short_with_many_reasons() {
        let reasons = [
            "tags",
            "billing data",
            "usage",
            "price",
            "inventory",
            "detail capture",
        ];
        let mut rows = Vec::new();
        for (check, reason) in CHECKS.iter().zip(reasons.iter().cycle()) {
            rows.push(Assessment {
                check,
                item: None,
                disposition: Disposition::NotAssessed(reason),
            });
        }
        let report = build_report(&rows);
        assert!(report.counts.not_assessed > 1);
        assert_eq!(
            report_empty_message(&report, State::Finding),
            format!(
                "No findings yet. None of the {} checks ran.",
                super::number(report.counts.not_assessed)
            )
        );
        let message = report_empty_message(&report, State::Finding);
        assert!(!message.contains("billing data"));
        assert!(!message.contains("detail capture"));
    }
}
