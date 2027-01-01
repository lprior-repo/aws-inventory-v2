use super::{DagView, input};
use crate::dag::layout::LayoutRect;
use crate::dag::view::{FIT_MARGIN, MAX_SCALE, ViewTransform, f32_of};
use crate::frame_harness::{path::PathState, report::Scene};
use makepad_widgets::{Cx, WidgetNode, dvec2};

impl DagView {
    pub fn harness_path(&mut self, cx: &mut Cx, state: PathState) {
        self.camera.stop();
        let fit = self.harness_fit_scale();
        let pan_zoom = (state.pan * 5.0).min(1.0);
        let scale =
            fit + (f64::from(MAX_SCALE) - fit) * state.zoom + (fit.max(1.0) - fit) * pan_zoom;
        let (x, y) = self.harness_center(&state);
        self.view = ViewTransform {
            scale: f32_of(scale),
            offset: dvec2(
                self.rect.size.x * 0.5 - x * scale,
                self.rect.size.y * 0.5 - y * scale,
            ),
        };
        self.redraw(cx);
    }

    fn harness_fit_scale(&self) -> f64 {
        let margin = f64::from(FIT_MARGIN) * 2.0;
        ((self.rect.size.x - margin).max(1.0) / f64::from(self.dag.width().max(1.0)))
            .min((self.rect.size.y - margin).max(1.0) / f64::from(self.dag.height().max(1.0)))
            .min(f64::from(MAX_SCALE))
    }

    fn harness_center(&self, state: &PathState) -> (f64, f64) {
        let center = (
            f64::from(self.dag.width()) * 0.5,
            f64::from(self.dag.height()) * 0.5,
        );
        let [Some(first), Some(middle), Some(last)] = self.resource_targets().map(|index| {
            index
                .and_then(|item_index| self.dag.rect(item_index))
                .map(layout_center)
        }) else {
            return center;
        };
        if state.pan <= 0.0 {
            let zoom_in = (state.zoom / 0.64).clamp(0.0, 1.0);
            return (
                center.0 + (first.0 - center.0) * zoom_in,
                center.1 + (first.1 - center.1) * zoom_in,
            );
        }
        let route = pan_route(state.pan);
        let (from, to, progress) = if route <= 0.5 {
            (center, middle, route * 2.0)
        } else {
            (middle, last, (route - 0.5) * 2.0)
        };
        (
            from.0 + (to.0 - from.0) * progress,
            from.1 + (to.1 - from.1) * progress,
        )
    }

    fn resource_targets(&self) -> [Option<usize>; 3] {
        let mut first = None;
        let mut last = None;
        let mut count = 0_usize;
        for &index in self.dag.order() {
            if self
                .graph
                .node(index)
                .is_some_and(|node| node.kind().is_resource())
            {
                first.get_or_insert(index);
                last = Some(index);
                count = count.saturating_add(1);
            }
        }
        let mut middle = None;
        let mut resource_index = 0_usize;
        for &index in self.dag.order() {
            if self
                .graph
                .node(index)
                .is_some_and(|node| node.kind().is_resource())
            {
                if resource_index == count / 2 {
                    middle = Some(index);
                    break;
                }
                resource_index = resource_index.saturating_add(1);
            }
        }
        [first, middle, last]
    }

    pub fn harness_click(&mut self, cx: &mut Cx, ordinal: u8) -> bool {
        let bounds = self.harness_bounds(0.0);
        let targets = self.resource_targets();
        let desired = match ordinal {
            0 => targets.first().copied().flatten(),
            1 => targets.get(1).copied().flatten(),
            _ => targets.get(2).copied().flatten(),
        };
        let Some(index) = desired else {
            return false;
        };
        let Some(rect) = self.dag.rect(index) else {
            return false;
        };
        let Some((x, y)) = visible_hit_point(rect, bounds) else {
            return false;
        };
        let abs = self.view.to_screen(self.rect, x, y);
        let Some(expected_id) = self.graph.node(index).map(|node| node.id().to_owned()) else {
            return false;
        };
        input::harness_single_tap(self, cx, abs);
        self.selection == Some(index) && self.selected_id() == Some(expected_id.as_str())
    }

    #[must_use]
    pub fn harness_scene(&self) -> Scene {
        Scene {
            nodes: self.node_count(),
            edges: self.edge_count(),
            labels: self.drawn_node_labels,
        }
    }

    #[must_use]
    pub fn harness_drawn(&self) -> bool {
        !self.needs_fit && self.rect.size.x >= 1.0 && self.rect.size.y >= 1.0
    }

    fn harness_bounds(&self, margin: f32) -> LayoutRect {
        let min = self.view.to_world(self.rect, self.rect.pos);
        let max = self.view.to_world(
            self.rect,
            dvec2(
                self.rect.pos.x + self.rect.size.x,
                self.rect.pos.y + self.rect.size.y,
            ),
        );
        LayoutRect {
            x: min.0.min(max.0) - margin,
            y: min.1.min(max.1) - margin,
            width: (max.0 - min.0).abs() + margin * 2.0,
            height: (max.1 - min.1).abs() + margin * 2.0,
        }
    }
}

fn pan_route(pan: f64) -> f64 {
    if pan <= 0.12 {
        pan / 0.24
    } else if pan <= 0.2 {
        0.5
    } else if pan <= 0.7 {
        0.5 + (pan - 0.2)
    } else {
        1.0
    }
    .clamp(0.0, 1.0)
}

fn layout_center(rect: LayoutRect) -> (f64, f64) {
    (
        f64::from(rect.x + rect.width * 0.5),
        f64::from(rect.center_y()),
    )
}

fn visible_hit_point(node: LayoutRect, bounds: LayoutRect) -> Option<(f32, f32)> {
    let left = node.x.max(bounds.x);
    let top = node.y.max(bounds.y);
    let right = node.right().min(bounds.right());
    let bottom = (node.y + node.height).min(bounds.y + bounds.height);
    if right <= left || bottom <= top {
        return None;
    }
    Some((left + (right - left) * 0.5, top + (bottom - top) * 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_node_uses_a_real_visible_hit_point() {
        let bounds = LayoutRect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let node = LayoutRect {
            x: 90.0,
            y: 40.0,
            width: 30.0,
            height: 30.0,
        };
        let point = visible_hit_point(node, bounds);
        assert!(point.is_some(), "expected visible overlap");
        if let Some((x, y)) = point {
            assert!(bounds.contains(x, y));
            assert!(node.contains(x, y));
        }
    }
    #[test]
    fn offscreen_node_has_no_click_target() {
        let bounds = LayoutRect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let node = LayoutRect {
            x: 101.0,
            y: 40.0,
            width: 30.0,
            height: 30.0,
        };
        assert!(visible_hit_point(node, bounds).is_none());
    }

    #[test]
    fn pan_route_reaches_each_waypoint_continuously() {
        assert_eq!(pan_route(0.0), 0.0);
        assert_eq!(pan_route(0.12), 0.5);
        assert_eq!(pan_route(0.2), 0.5);
        assert_eq!(pan_route(0.7), 1.0);
        assert_eq!(pan_route(0.8), 1.0);
        assert!(pan_route(0.4) > pan_route(0.2));
        assert_eq!(pan_route(0.16), pan_route(0.2));
    }
}
