use super::{App, ViewMode};
use crate::cost_runners::CostRunnersPanel;
use makepad_widgets::{Cx, LiveId, ids};

impl App {
    fn with_cost_runners_panel<T>(
        &self,
        cx: &mut Cx,
        act: impl FnOnce(&mut CostRunnersPanel, &mut Cx) -> T,
    ) -> Option<T> {
        self.ui
            .widget(cx, ids!(cost_runners_panel))
            .borrow_mut::<CostRunnersPanel>()
            .map(|mut panel| act(&mut panel, cx))
    }

    pub(super) fn refresh_cost_runners(&mut self, cx: &mut Cx) {
        if self.view_mode == ViewMode::Cost {
            self.with_cost_runners_panel(cx, CostRunnersPanel::start_loading);
        }
    }
}
