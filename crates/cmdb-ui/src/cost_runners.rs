use inventory_cost_runners::model::RunReport;
use makepad_widgets::{
    Actions, Apply, Area, ButtonAction, ButtonWidgetExt, Cx, Cx2d, DVec2, DrawStep, DrawStepApi,
    Event, LabelWidgetExt, LabelWidgetRefExt, LiveId, PortalList, PortalListWidgetExt,
    PortalListWidgetRefExt, Scope, Script, ScriptApply, ScriptDeriveMarker, ScriptHook, ScriptNew,
    ScriptObject, ScriptTypeId, ScriptTypeProps, ScriptValue, ScriptVm, ScriptVmCx,
    TextInputWidgetExt, Vec2d, View, Walk, Widget, WidgetActionsApi, WidgetNode, WidgetRef,
    WidgetRegister, WidgetUid, id, ids, live_id, register_widget, script_proto_build_c,
    script_proto_inner, script_type_check_c,
};
use model::Filter;

pub(crate) mod model;
mod ui;
pub use ui::script_mod;

#[derive(Script, ScriptHook, Widget)]
pub struct CostRunnersPanel {
    #[deref]
    view: View,
    #[rust]
    report: Option<Result<RunReport, String>>,
    #[rust]
    filter: Filter,
    #[rust]
    generation: u64,
}

impl CostRunnersPanel {
    pub(crate) fn needs_report(&self) -> bool {
        self.report.is_none()
    }

    pub(crate) fn start_loading(&mut self, cx: &mut Cx) {
        self.report = None;
        self.refresh(cx);
    }

    pub(crate) fn set_report(&mut self, cx: &mut Cx, report: Result<RunReport, String>) {
        self.report = Some(report);
        self.refresh(cx);
    }

    fn refresh(&mut self, cx: &mut Cx) {
        self.generation = self.generation.wrapping_add(1);
        let summary = match self.report.as_ref() {
            Some(Ok(report)) => {
                let summary = report.summary();
                format!(
                    "{} questions, {} rows, {} complete, {} coverage incomplete",
                    summary.total, summary.rows, summary.complete, summary.coverage_incomplete
                )
            }
            _ => String::from("—"),
        };
        self.view
            .label(cx, ids!(cost_runners_summary))
            .set_text(cx, &summary);
    }
}

impl Widget for CostRunnersPanel {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }
}
