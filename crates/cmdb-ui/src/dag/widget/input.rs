use makepad_widgets::event::DigitId;
use makepad_widgets::*;

use super::{DagEdgeAction, DagOpenAction, DagSelectAction, DagView, DragState};
use crate::dag::view::{ViewTransform, f32_of};

const CLICK_SLOP: f64 = 4.0;
/// A release this long after the last pointer motion is a stop, not a fling.
const FLING_WINDOW: f64 = 0.08;
/// Weight of the newest pointer sample in the drag velocity estimate.
const VELOCITY_BLEND: f64 = 0.6;

pub(super) fn harness_single_tap(view: &mut DagView, cx: &mut Cx, abs: DVec2) {
    select_single_tap(view, cx, abs);
}

pub(super) fn handle_event(view: &mut DagView, cx: &mut Cx, event: &Event) {
    let area = view.draw_bg.area();
    match event.hits_with_capture_overload(cx, area, true) {
        Hit::FingerDown(fe) if fe.is_primary_hit() => {
            press(view, cx, fe.abs, fe.time, fe.digit_id, area);
        }
        Hit::FingerMove(fe) => moved(view, cx, fe.abs, fe.time),
        Hit::FingerUp(fe) => release(view, cx, &fe),
        Hit::FingerHoverIn(_) => cx.set_cursor(MouseCursor::Grab),
        Hit::FingerHoverOut(_) => leave(view, cx),
        Hit::FingerScroll(fs) => scroll(view, cx, event, fs.scroll, fs.abs, area),
        Hit::KeyDown(ke) if ke.key_code == KeyCode::Escape => view.clear_focus(cx),
        _ => {}
    }
}

fn press(view: &mut DagView, cx: &mut Cx, abs: DVec2, time: f64, digit: DigitId, area: Area) {
    view.camera.stop();
    view.drag = Some(DragState {
        start_abs: abs,
        start_offset: view.view.offset,
        moved: 0.0,
        last_abs: abs,
        last_time: time,
        velocity: DVec2::default(),
    });
    cx.claim_finger_drag(digit);
    cx.set_key_focus(area);
    cx.set_cursor(MouseCursor::Grabbing);
}

fn moved(view: &mut DagView, cx: &mut Cx, abs: DVec2, time: f64) {
    update_hover(view, cx, abs);
    let Some(mut drag) = view.drag else {
        return;
    };
    let delta = dvec2(abs.x - drag.start_abs.x, abs.y - drag.start_abs.y);
    drag.moved = drag.moved.max(delta.x.hypot(delta.y));
    let dt = time - drag.last_time;
    if dt > f64::EPSILON {
        let sample = dvec2(
            (abs.x - drag.last_abs.x) / dt,
            (abs.y - drag.last_abs.y) / dt,
        );
        drag.velocity = dvec2(
            drag.velocity.x + (sample.x - drag.velocity.x) * VELOCITY_BLEND,
            drag.velocity.y + (sample.y - drag.velocity.y) * VELOCITY_BLEND,
        );
        drag.last_abs = abs;
        drag.last_time = time;
    }
    view.drag = Some(drag);
    let panned = ViewTransform {
        scale: view.view.scale,
        offset: drag.start_offset,
    }
    .panned(delta);
    view.view = view.bounded(panned);
    view.redraw(cx);
}

fn release(view: &mut DagView, cx: &mut Cx, fe: &FingerUpEvent) {
    cx.set_cursor(MouseCursor::Grab);
    let Some(drag) = view.drag.take() else {
        return;
    };
    if fe.cancelled {
        return;
    }
    if drag.moved > CLICK_SLOP {
        if !view.reduced_motion && fe.time - drag.last_time <= FLING_WINDOW {
            view.camera.fling(drag.velocity);
            view.kick(cx);
        }
        return;
    }
    match fe.tap_count {
        1 => select_single_tap(view, cx, fe.abs),
        // Double-click opens the node (the explorer expands it); Shift
        // double-click keeps the older focus toggle.
        2 if fe.modifiers.shift => view.toggle_focus(cx, view.tap_id.clone()),
        2 => emit_open(view, cx),
        _ => {}
    }
}

fn emit_open(view: &mut DagView, cx: &mut Cx) {
    let Some(id) = view.tap_id.clone() else {
        return;
    };
    cx.widget_action(view.uid, DagOpenAction { id: Some(id) });
}

fn select_single_tap(view: &mut DagView, cx: &mut Cx, abs: DVec2) {
    let node = hit_node(view, abs);
    // A node wins over an edge; an edge click leaves the node selection as it is.
    if node.is_none()
        && let Some(slot) = view.edge_at(abs)
    {
        view.tap_id = None;
        view.select_edge(cx, Some(slot));
        cx.widget_action(view.uid, DagEdgeAction { slot: Some(slot) });
        return;
    }
    view.tap_id = node
        .and_then(|index| view.graph.node(index))
        .map(|node| node.id().to_owned());
    select_node(view, cx, node);
}

fn leave(view: &mut DagView, cx: &mut Cx) {
    if view.hover.take().is_some() {
        view.hover_changed(cx);
    }
}

fn scroll(view: &mut DagView, cx: &mut Cx, event: &Event, scroll: DVec2, abs: DVec2, area: Area) {
    let owned = matches!(event, Event::Scroll(se)
        if cx.is_scroll_owner(se, area, Vec2Index::Y, true)
            || cx.is_scroll_owner(se, area, Vec2Index::X, true));
    if !owned {
        return;
    }
    let delta = if scroll.y.abs() > f64::EPSILON {
        scroll.y
    } else {
        scroll.x
    };
    zoom_at(view, cx, delta, abs);
}

fn hit_node(view: &DagView, abs: DVec2) -> Option<usize> {
    let (x, y) = view.view.to_world(view.rect, abs);
    view.dag.hit_test(x, y)
}

fn update_hover(view: &mut DagView, cx: &mut Cx, abs: DVec2) {
    let node = hit_node(view, abs);
    if node != view.hover {
        view.hover = node;
        view.hover_changed(cx);
    }
}

fn select_node(view: &mut DagView, cx: &mut Cx, node: Option<usize>) {
    view.select_edge(cx, None);
    if view.selection == node {
        return;
    }
    view.selection = node;
    view.flow_changed(cx);
    if let Some(node) = node {
        view.start_pulse(cx, node);
    }
    view.redraw(cx);
    emit_selection(view, cx);
}

fn emit_selection(view: &mut DagView, cx: &mut Cx) {
    let Some(index) = view.selection else {
        cx.widget_action(view.uid, DagSelectAction { id: None });
        return;
    };
    let is_resource = view
        .graph
        .node(index)
        .is_some_and(|node| node.kind().is_resource());
    if !is_resource {
        return;
    }
    let id = view.selected_id().map(str::to_owned);
    cx.widget_action(view.uid, DagSelectAction { id });
}

fn zoom_at(view: &mut DagView, cx: &mut Cx, scroll: f64, anchor: DVec2) {
    if scroll.abs() <= f64::EPSILON {
        return;
    }
    let steps = (scroll.abs() / 64.0).clamp(0.05, 1.0);
    let base = if scroll > 0.0 { 0.9_f64 } else { 1.0 / 0.9 };
    let factor = f32_of(base.powf(steps));
    if view.reduced_motion {
        view.view = view.bounded(view.view.zoomed(factor, anchor, view.rect));
        view.redraw(cx);
    } else {
        view.camera.zoom_by(view.view, factor, anchor);
        view.kick(cx);
    }
}
