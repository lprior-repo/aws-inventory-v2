use super::{AgeBucket, badge, kind_pill_hugs};
use makepad_widgets::{
    Cx2d, LabelWidgetRefExt, LiveId, ScriptApply, ScriptMod, Vec4f, ViewWidgetRefExt, WidgetRef,
    WidgetUid, ids, script_apply_eval,
};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct RowStyle {
    hug: bool,
    fill: Vec4f,
    border: Vec4f,
    dot: Option<u32>,
}

impl RowStyle {
    pub(super) fn new(kind: &str, friendly: &str, age: Option<AgeBucket>) -> Self {
        Self {
            hug: kind_pill_hugs(friendly),
            fill: badge::pill_fill(kind),
            border: badge::pill_border(kind),
            dot: age.and_then(AgeBucket::dot_rgb),
        }
    }

    pub(super) fn apply(self, cx: &mut Cx2d, item: &WidgetRef) {
        let mut pill = item.view(cx, ids!(kind_pill));
        let mut label = item.label(cx, ids!(kind));
        if self.hug {
            script_apply_eval!(cx, pill, { width: mod.turtle.Fit });
            script_apply_eval!(cx, label, { width: mod.turtle.Fit });
        } else {
            script_apply_eval!(cx, pill, { width: mod.turtle.Fill });
            script_apply_eval!(cx, label, { width: mod.turtle.Fill });
        }
        let fill = self.fill;
        let border = self.border;
        script_apply_eval!(cx, pill, { draw_bg +: { color: #(fill), border_color: #(border) } });

        let mut dot = item.view(cx, ids!(age_dot));
        match self.dot {
            Some(rgb) => {
                let colour = badge::hex(rgb);
                dot.set_visible(cx, true);
                script_apply_eval!(cx, dot, { draw_bg +: { color: #(colour) } });
            }
            None => dot.set_visible(cx, false),
        }
    }
}

#[derive(Default)]
pub(super) struct VisibleStyles {
    previous: HashMap<WidgetUid, RowStyle>,
    current: HashMap<WidgetUid, RowStyle>,
}

impl VisibleStyles {
    pub(super) fn begin_draw(&mut self) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
    }

    pub(super) fn needs_apply(&mut self, uid: WidgetUid, existed: bool, style: &RowStyle) -> bool {
        let prior = self
            .current
            .insert(uid, *style)
            .or_else(|| self.previous.get(&uid).copied());
        !existed || prior != Some(*style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_style_survives_reordering_and_reapplies_on_recycling_or_absence() {
        let mut cache = VisibleStyles::default();
        let first = WidgetUid::new();
        let second = WidgetUid::new();
        let style = RowStyle::new("AWS::EC2::Instance", "EC2 · Instance", Some(AgeBucket::Day));
        cache.begin_draw();
        assert!(cache.needs_apply(first, false, &style));
        assert!(cache.needs_apply(second, false, &style));
        cache.begin_draw();
        assert!(!cache.needs_apply(second, true, &style));
        assert!(!cache.needs_apply(first, true, &style));
        cache.begin_draw();
        assert!(cache.needs_apply(first, false, &style));
        cache.begin_draw();
        assert!(cache.needs_apply(second, true, &style));
        assert!(!cache.needs_apply(first, true, &style));
    }

    #[test]
    fn width_colour_and_age_changes_restyle_the_same_widget_once() {
        let mut cache = VisibleStyles::default();
        let uid = WidgetUid::new();
        for style in [
            RowStyle::new("AWS::EC2::Instance", "EC2 · Instance", None),
            RowStyle::new(
                "AWS::EC2::NetworkInterface",
                "EC2 · Network interface",
                None,
            ),
            RowStyle::new("unknown", "An unknown long kind", None),
            RowStyle::new("unknown", "An unknown long kind", Some(AgeBucket::Day)),
            RowStyle::new("unknown", "An unknown long kind", Some(AgeBucket::Week)),
            RowStyle::new("unknown", "An unknown long kind", Some(AgeBucket::Month)),
            RowStyle::new("unknown", "An unknown long kind", Some(AgeBucket::Older)),
        ] {
            cache.begin_draw();
            assert!(cache.needs_apply(uid, true, &style));
            cache.begin_draw();
            assert!(!cache.needs_apply(uid, true, &style));
        }
    }
}
