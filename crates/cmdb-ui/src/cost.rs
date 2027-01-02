use cmdb_ui::naming::{grouped, items};
use inventory_core::inventory::ResourceKey;
use makepad_widgets::{
    Actions, Animate, Apply, Area, ButtonAction, ButtonWidgetExt, CheckBoxWidgetExt, Cx, Cx2d,
    DVec2, DrawStep, DrawStepApi, Event, LabelWidgetExt, LabelWidgetRefExt, LiveId, PortalList,
    PortalListWidgetExt, PortalListWidgetRefExt, Scope, Script, ScriptApply, ScriptDeriveMarker,
    ScriptHook, ScriptNew, ScriptObject, ScriptTypeId, ScriptTypeProps, ScriptValue, ScriptVm,
    ScriptVmCx, TextInputWidgetExt, Vec2d, View, Walk, Widget, WidgetActionsApi, WidgetNode,
    WidgetRef, WidgetRegister, WidgetUid, id, ids, live_id, register_widget, script_proto_build_c,
    script_proto_inner, script_type_check_c,
};
use model::{CostReport, State, dollars, matching};

pub(crate) mod model;
mod ui;
pub use ui::script_mod;

const FILTERS: [(State, &[LiveId]); 3] = [
    (State::Finding, ids!(cost_findings)),
    (State::NoFinding, ids!(cost_clear)),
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
    #[rust]
    state: Option<State>,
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

    fn summary(&self) -> String {
        let Some(Ok(report)) = &self.report else {
            return String::new();
        };
        let counts = &report.counts;
        let saving = if counts.usd_micros > 0 {
            format!("  ·  {} possible saving", dollars(counts.usd_micros))
        } else {
            String::new()
        };
        let unpriced = if counts.unpriced > 0 {
            format!("  ·  {} without a price", number(counts.unpriced))
        } else {
            String::new()
        };
        format!(
            "{} of {} checks ran  ·  {}{saving}{unpriced}",
            number(counts.checks.saturating_sub(counts.not_assessed)),
            number(counts.checks),
            items(counts.findings, "finding", "findings"),
        )
    }

    fn refresh(&mut self, cx: &mut Cx) {
        self.generation = self.generation.wrapping_add(1);
        let query = self.view.text_input(cx, ids!(find_cost_check)).text();
        self.matches = match &self.report {
            Some(Ok(report)) => matching(&report.entries, &query, self.state),
            Some(Err(_)) | None => Vec::new(),
        };
        let summary = self.summary();
        self.view
            .label(cx, ids!(cost_summary))
            .set_text(cx, &summary);
        for (state, id) in FILTERS {
            let count = match &self.report {
                Some(Ok(report)) => matching(&report.entries, &query, Some(state)).len(),
                Some(Err(_)) | None => 0,
            };
            let check = self.view.check_box(cx, id);
            self.view
                .widget(cx, id)
                .set_text(cx, &format!("{} ({})", state.label(), number(count)));
            check.set_active(cx, self.state == Some(state), Animate::No);
        }
        self.view
            .button(cx, ids!(cost_clear_search))
            .set_enabled(cx, !query.is_empty() || self.state.is_some());
        let empty = self.matches.is_empty();
        self.view
            .widget(cx, ids!(cost_table))
            .set_visible(cx, !empty);
        let message = self.view.label(cx, ids!(cost_empty));
        message.set_visible(cx, empty);
        if empty {
            message.set_text(
                cx,
                match &self.report {
                    None => "Running cost checks…",
                    Some(Err(error)) => error,
                    Some(Ok(_)) => "No matching checks. Try another search or clear it.",
                },
            );
        }
        let list = self.view.portal_list(cx, ids!(cost_list));
        list.stop_scrolling();
        list.set_first_id_and_scroll(0, 0.0);
        self.view.redraw(cx);
    }

    pub(crate) fn clear_search(&mut self, cx: &mut Cx) {
        self.view
            .text_input(cx, ids!(find_cost_check))
            .set_text(cx, "");
        self.state = None;
        self.refresh(cx);
    }

    pub(crate) fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) -> Option<ResourceKey> {
        if self
            .view
            .button(cx, ids!(cost_clear_search))
            .clicked(actions)
        {
            self.clear_search(cx);
            return None;
        }
        for (state, id) in FILTERS {
            if let Some(active) = self.view.check_box(cx, id).changed(actions) {
                self.state = active.then_some(state);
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
            for (state, id) in [
                (State::Finding, ids!(cost_state_finding)),
                (State::NoFinding, ids!(cost_state_clear)),
                (State::NotAssessed, ids!(cost_state_missing)),
            ] {
                item.label(cx, id).set_visible(cx, entry.state == state);
            }
            item.label(cx, ids!(cost_amount))
                .set_text(cx, &entry.amount);
            let button = item.widget(cx, ids!(view_cost_resource));
            button.set_visible(cx, entry.resource.is_some());
            button.set_action_data((self.generation, position));
            item.draw_all_unscoped(cx);
        }
    }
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
