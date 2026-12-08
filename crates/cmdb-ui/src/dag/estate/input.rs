//! Pointer input for the estate map: drag to pan (with fling), wheel to zoom,
//! hover to light a dot's connections, click to select, double-click to open.

use makepad_widgets::*;

use super::layout::EstateLayout;
use super::{Drag, EstateMap, EstateMapAction};
use crate::dag::view::{ViewTransform, f32_of};

const CLICK_SLOP: f64 = 4.0;
/// A release this long after the last pointer motion is a stop, not a fling.
const FLING_WINDOW: f64 = 0.08;
/// Weight of the newest pointer sample in the drag velocity estimate.
const VELOCITY_BLEND: f64 = 0.6;
/// Screen pixels around a dot that still count as hitting it.
const HIT_SLOP: f64 = 4.0;

pub(super) fn handle_event(map: &mut EstateMap, cx: &mut Cx, event: &Event) {
    let area = map.draw_bg.area();
    match event.hits_with_capture_overload(cx, area, true) {
        Hit::FingerDown(fe) if fe.is_primary_hit() => {
            map.camera.stop();
            // A new press starts a new click; only its own first tap may be
            // opened by a double-click.
            if fe.tap_count <= 1 {
                map.tap_key = None;
            }
            map.drag = Some(Drag {
                start_abs: fe.abs,
                start_offset: map.view.offset,
                moved: 0.0,
                last_abs: fe.abs,
                last_time: fe.time,
                velocity: DVec2::default(),
            });
            cx.claim_finger_drag(fe.digit_id);
            cx.set_key_focus(area);
            cx.set_cursor(MouseCursor::Grabbing);
        }
        Hit::FingerMove(fe) => moved(map, cx, fe.abs, fe.time),
        Hit::FingerHoverIn(fe) | Hit::FingerHoverOver(fe) => {
            map.pointer = Some(fe.abs);
            let node = hit(map, fe.abs);
            map.set_hover(cx, node);
        }
        Hit::FingerUp(fe) => release(map, cx, &fe),
        Hit::FingerHoverOut(_) => {
            map.pointer = None;
            map.set_hover(cx, None);
        }
        Hit::FingerScroll(fs) => scroll(map, cx, event, fs.scroll, fs.abs, area),
        Hit::KeyDown(ke) if ke.key_code == KeyCode::Escape => select(map, cx, None),
        _ => {}
    }
}

#[allow(clippy::arithmetic_side_effects)]
fn moved(map: &mut EstateMap, cx: &mut Cx, abs: DVec2, time: f64) {
    map.pointer = Some(abs);
    let Some(mut drag) = map.drag else {
        let node = hit(map, abs);
        map.set_hover(cx, node);
        return;
    };
    let delta = abs - drag.start_abs;
    drag.moved = drag.moved.max(delta.x.hypot(delta.y));
    let dt = time - drag.last_time;
    if dt > f64::EPSILON {
        let sample = (abs - drag.last_abs) / dt;
        drag.velocity = drag.velocity + (sample - drag.velocity) * VELOCITY_BLEND;
        drag.last_abs = abs;
        drag.last_time = time;
    }
    map.drag = Some(drag);
    if drag.moved <= CLICK_SLOP {
        return;
    }
    if map.hover.is_some() {
        map.set_hover(cx, None);
    }
    let panned = ViewTransform {
        scale: map.view.scale,
        offset: drag.start_offset,
    }
    .panned(delta);
    map.view = map.bounded(panned);
    map.at_home = false;
    map.redraw(cx);
}

fn release(map: &mut EstateMap, cx: &mut Cx, fe: &FingerUpEvent) {
    cx.set_cursor(MouseCursor::Grab);
    let Some(drag) = map.drag.take() else {
        return;
    };
    if fe.cancelled {
        return;
    }
    if drag.moved > CLICK_SLOP {
        if !map.reduced_motion && fe.time - drag.last_time <= FLING_WINDOW {
            map.camera.fling(drag.velocity);
            map.kick(cx);
        }
        return;
    }
    match fe.tap_count {
        1 => {
            let node = hit(map, fe.abs);
            map.tap_key = node.and_then(|node| map.model.key(node)).map(str::to_owned);
            select(map, cx, node);
        }
        // The first tap's dot: a double-click opens what was just selected.
        2 => {
            if let Some(key) = map.tap_key.clone() {
                cx.widget_action(
                    map.uid,
                    EstateMapAction {
                        key: Some(key),
                        open: true,
                    },
                );
            }
        }
        _ => {}
    }
}

/// Select a dot (or clear with `None`) and tell the app.
pub(super) fn select(map: &mut EstateMap, cx: &mut Cx, node: Option<usize>) {
    if map.selected == node {
        return;
    }
    map.selected = node;
    map.redraw(cx);
    let key = node.and_then(|node| map.model.key(node)).map(str::to_owned);
    cx.widget_action(map.uid, EstateMapAction { key, open: false });
}

fn scroll(map: &mut EstateMap, cx: &mut Cx, event: &Event, scroll: DVec2, abs: DVec2, area: Area) {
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
    if delta.abs() <= f64::EPSILON {
        return;
    }
    let steps = (delta.abs() / 64.0).clamp(0.05, 1.0);
    let base = if delta > 0.0 { 0.9_f64 } else { 1.0 / 0.9 };
    let factor = f32_of(base.powf(steps));
    map.at_home = false;
    let floor = map.min_scale();
    if map.reduced_motion {
        map.view = map.bounded(map.view.zoomed_within(factor, abs, map.map_rect, floor));
        map.hover_at_pointer();
        map.redraw(cx);
    } else {
        map.camera.zoom_within(map.view, factor, abs, floor);
        map.kick(cx);
    }
}

/// The dot under `abs`, if any; the floating legend swallows the pointer.
pub(super) fn hit(map: &EstateMap, abs: DVec2) -> Option<usize> {
    hit_at(
        map.model.layout(),
        map.view,
        map.map_rect,
        map.legend_rect,
        abs,
    )
}

/// The dot under screen point `abs` in a map drawn with `view` relative to
/// `map_rect`; nothing under `blocked` (an overlay such as the legend).
/// Pointer events only arrive inside the widget, so `abs` is not bounded
/// here: dots panned anywhere on the canvas stay clickable.
pub(super) fn hit_at(
    layout: &EstateLayout,
    view: ViewTransform,
    map_rect: Rect,
    blocked: Rect,
    abs: DVec2,
) -> Option<usize> {
    if blocked.size.x > 0.0 && blocked.contains(abs) {
        return None;
    }
    let (x, y) = view.to_world(map_rect, abs);
    let slop = f32_of(HIT_SLOP / f64::from(view.scale.max(0.01)));
    layout.hit_test(x, y, slop)
}
