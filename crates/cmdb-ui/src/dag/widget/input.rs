use makepad_widgets::event::DigitId;
use makepad_widgets::{
    Area, Cx, DVec2, Event, FingerUpEvent, Hit, KeyCode, MouseCursor, Vec2Index, WidgetActionCxExt,
    WidgetNode, dvec2,
};

use super::{DagEdgeAction, DagOpenAction, DagSelectAction, DagView, DragState};
use crate::dag::motion::{PanRelease, scroll_zoom_factor};
use crate::dag::view::ViewTransform;

const CLICK_SLOP: f64 = 4.0;
const VELOCITY_BLEND: f64 = 0.6;

pub(super) fn harness_single_tap(view: &mut DagView, cx: &mut Cx, abs: DVec2) {
    select_single_tap(view, cx, abs);
}

pub(super) fn handle_event(view: &mut DagView, cx: &mut Cx, event: &Event) {
    let area = view.draw_bg.area();
    match event.hits_with_capture_overload(cx, area, true) {
        Hit::FingerDown(fe) if fe.is_primary_hit() => {
            press(view, cx, (fe.abs, fe.time, fe.digit_id), &area);
        }
        Hit::FingerMove(fe) => moved(view, cx, fe.abs, fe.time),
        Hit::FingerUp(fe) => release(view, cx, &fe),
        Hit::FingerHoverIn(fe) | Hit::FingerHoverOver(fe) if view.drag.is_none() => {
            cx.set_cursor(MouseCursor::Grab);
            update_hover(view, cx, fe.abs);
        }
        Hit::FingerHoverOut(_) => leave(view, cx),
        Hit::FingerScroll(fs) => scroll(
            view,
            cx,
            ScrollInput {
                event,
                delta: fs.scroll,
                abs: fs.abs,
                area,
            },
        ),
        Hit::KeyDown(ke) if ke.key_code == KeyCode::Escape => view.clear_focus(cx),
        Hit::KeyFocus(_)
        | Hit::KeyFocusLost(_)
        | Hit::KeyDown(_)
        | Hit::KeyUp(_)
        | Hit::Trigger(_)
        | Hit::TextInput(_)
        | Hit::TextRangeReplace(_)
        | Hit::TextCopy(_)
        | Hit::TextCut(_)
        | Hit::ImeAction(_)
        | Hit::FingerPinch(_)
        | Hit::FingerDown(_)
        | Hit::FingerHoverIn(_)
        | Hit::FingerHoverOver(_)
        | Hit::FingerLongPress(_)
        | Hit::SelectionHandleDrag(_)
        | Hit::Nothing => {}
    }
}

fn press(view: &mut DagView, cx: &mut Cx, (abs, time, digit): (DVec2, f64, DigitId), area: &Area) {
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
    cx.set_key_focus(*area);
    cx.set_cursor(MouseCursor::Grabbing);
}

fn moved(view: &mut DagView, cx: &mut Cx, abs: DVec2, time: f64) {
    let Some(mut drag) = view.drag else {
        update_hover(view, cx, abs);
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
    if drag.moved <= CLICK_SLOP {
        return;
    }
    leave(view, cx);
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
        view.camera.finish_pan(
            &fe.device,
            drag.velocity,
            &PanRelease::new(drag.moved, fe.time - drag.last_time, view.reduced_motion),
        );
        if view.camera.is_active() {
            view.kick(cx);
        } else {
            update_hover(view, cx, fe.abs);
        }
        return;
    }
    match fe.tap_count {
        1 => select_single_tap(view, cx, fe.abs),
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
        .map(|item_node| item_node.id().to_owned());
    select_node(view, cx, node);
}

fn leave(view: &mut DagView, cx: &mut Cx) {
    if view.hover.take().is_some() {
        view.hover_changed(cx);
    }
}

struct ScrollInput<'a> {
    event: &'a Event,
    delta: DVec2,
    abs: DVec2,
    area: Area,
}

fn scroll(view: &mut DagView, cx: &mut Cx, input: ScrollInput<'_>) {
    let owned = matches!(input.event, Event::Scroll(se)
        if cx.is_scroll_owner(se, input.area, Vec2Index::Y, true)
            || cx.is_scroll_owner(se, input.area, Vec2Index::X, true));
    if !owned {
        return;
    }
    let Some(factor) = scroll_zoom_factor(input.delta) else {
        return;
    };
    let floor = ViewTransform::zoom_floor(&view.rect, view.dag.width(), view.dag.height());
    if view.reduced_motion {
        view.view = view.bounded(view.view.zoomed_within(factor, input.abs, view.rect, floor));
        view.redraw(cx);
    } else {
        view.camera.zoom_within(view.view, factor, input.abs, floor);
        view.kick(cx);
    }
}

pub(super) fn hit_node(view: &DagView, abs: DVec2) -> Option<usize> {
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
    if let Some(present_node) = node {
        view.start_pulse(cx, present_node);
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
