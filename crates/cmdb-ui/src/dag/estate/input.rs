use std::borrow::Borrow;

use makepad_widgets::{
    Cx, DVec2, Event, FingerUpEvent, Hit, KeyCode, MouseCursor, Rect, Vec2Index, WidgetActionCxExt,
    WidgetNode, dvec2,
};

use super::layout::EstateLayout;
use super::model::EstateModel;
use super::{Drag, EstateMap, EstateMapAction};
use crate::dag::motion::{PanRelease, scroll_zoom_factor};
use crate::dag::view::{ViewTransform, f32_of};

pub(super) const CLICK_SLOP: f64 = 4.0;
const VELOCITY_BLEND: f64 = 0.6;
const HIT_SLOP: f64 = 4.0;
const KEY_PAN: f64 = 80.0;
const KEY_ZOOM: f32 = 1.25;
const LARGEST_DOT_SCALE: f32 = 1.25;

pub(super) fn handle_event(map: &mut EstateMap, cx: &mut Cx, event: &Event) {
    let area = map.draw_bg.area();
    match event.hits_with_capture_overload(cx, area, true) {
        Hit::FingerDown(fe) if fe.is_primary_hit() => {
            map.camera.stop();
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
        Hit::FingerScroll(fs) => scroll(map, cx, event, fs.scroll, fs.abs),
        Hit::KeyDown(ke) => key_down(map, cx, ke.key_code),
        Hit::KeyFocus(_)
        | Hit::KeyFocusLost(_)
        | Hit::KeyUp(_)
        | Hit::Trigger(_)
        | Hit::TextInput(_)
        | Hit::TextRangeReplace(_)
        | Hit::TextCopy(_)
        | Hit::TextCut(_)
        | Hit::ImeAction(_)
        | Hit::FingerPinch(_)
        | Hit::FingerDown(_)
        | Hit::FingerLongPress(_)
        | Hit::SelectionHandleDrag(_)
        | Hit::Nothing => {}
    }
}

pub(super) fn key_down(map: &mut EstateMap, cx: &mut Cx, key: KeyCode) {
    let pan = match key {
        KeyCode::Escape => return select(map, cx, None),
        KeyCode::Equals | KeyCode::NumpadAdd => return key_zoom(map, cx, KEY_ZOOM),
        KeyCode::Minus | KeyCode::NumpadSubtract => return key_zoom(map, cx, KEY_ZOOM.recip()),
        KeyCode::Key0 | KeyCode::Numpad0 | KeyCode::Home => return map.fit(cx),
        KeyCode::ArrowLeft => dvec2(KEY_PAN, 0.0),
        KeyCode::ArrowRight => dvec2(-KEY_PAN, 0.0),
        KeyCode::ArrowUp => dvec2(0.0, KEY_PAN),
        KeyCode::ArrowDown => dvec2(0.0, -KEY_PAN),
        _ => return,
    };
    map.camera.stop();
    map.view = map.bounded(&map.view.panned(pan));
    map.at_home = false;
    map.hover_at_pointer();
    map.redraw(cx);
}

fn key_zoom(map: &mut EstateMap, cx: &mut Cx, factor: f32) {
    let Rect { pos, size } = map.map_rect;
    let centre = dvec2(size.x.mul_add(0.5, pos.x), size.y.mul_add(0.5, pos.y));
    zoom(map, cx, factor, centre);
}

fn moved(map: &mut EstateMap, cx: &mut Cx, abs: DVec2, time: f64) {
    map.pointer = Some(abs);
    let Some(mut drag) = map.drag else {
        let node = hit(map, abs);
        map.set_hover(cx, node);
        return;
    };
    let delta = dvec2(abs.x - drag.start_abs.x, abs.y - drag.start_abs.y);
    drag.moved = drag.moved.max(delta.x.hypot(delta.y));
    let dt = time - drag.last_time;
    if dt > f64::EPSILON {
        let blend = |current: f64, last: f64, velocity: f64| {
            let sample = (current - last) / dt;
            velocity + (sample - velocity) * VELOCITY_BLEND
        };
        drag.velocity = dvec2(
            blend(abs.x, drag.last_abs.x, drag.velocity.x),
            blend(abs.y, drag.last_abs.y, drag.velocity.y),
        );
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
    map.view = map.bounded(&panned);
    map.at_home = false;
    map.redraw(cx);
}

fn release(map: &mut EstateMap, cx: &mut Cx, fe: &FingerUpEvent) {
    cx.set_cursor(MouseCursor::Grab);
    let Some(drag) = map.drag.take() else {
        return;
    };
    if fe.cancelled || drag.moved > CLICK_SLOP {
        if !fe.cancelled {
            let release = PanRelease::new(drag.moved, fe.time - drag.last_time, map.reduced_motion);
            map.camera.finish_pan(&fe.device, drag.velocity, &release);
            if map.camera.is_active() {
                map.kick(cx);
            }
        }
        map.pointer = (!fe.cancelled && map.map_rect.contains(fe.abs)).then_some(fe.abs);
        if !map.camera.is_active() {
            let node = map.pointer.and_then(|abs| hit(map, abs));
            map.set_hover(cx, node);
        }
        map.redraw(cx);
        return;
    }
    map.hold_tip(cx);
    match fe.tap_count {
        1 => select(map, cx, click_target(map, fe.abs)),
        2 => {
            if let Some(key) = opened_key(&map.model, click_target(map, fe.abs)) {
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

pub(super) fn opened_key(model: &EstateModel, node: Option<usize>) -> Option<String> {
    node.and_then(|item_node| model.key(item_node))
        .map(str::to_owned)
}

pub(super) fn select(map: &mut EstateMap, cx: &mut Cx, node: Option<usize>) {
    if map.selected == node {
        return;
    }
    map.selected = node;
    map.selection_changed(cx);
    map.redraw(cx);
    let key = opened_key(&map.model, node);
    cx.widget_action(map.uid, EstateMapAction { key, open: false });
}

fn scroll(
    map: &mut EstateMap,
    cx: &mut Cx,
    event: &Event,
    scroll: impl Borrow<DVec2>,
    abs: impl Borrow<DVec2>,
) {
    let (scroll, abs) = (scroll.borrow(), abs.borrow());
    let area = map.draw_bg.area();
    let owned = matches!(event, Event::Scroll(se)
        if cx.is_scroll_owner(se, area, Vec2Index::Y, true)
            || cx.is_scroll_owner(se, area, Vec2Index::X, true));
    if !owned {
        return;
    }
    let Some(factor) = scroll_zoom_factor(*scroll) else {
        return;
    };
    map.pointer = Some(*abs);
    zoom(map, cx, factor, *abs);
}

fn zoom(map: &mut EstateMap, cx: &mut Cx, factor: f32, anchor: DVec2) {
    map.tip_changed(cx);
    map.at_home = false;
    let floor = map.min_scale();
    if map.reduced_motion {
        map.view = map.bounded(&map.view.zoomed_within(factor, anchor, map.map_rect, floor));
        map.hover_at_pointer();
        map.redraw(cx);
    } else {
        map.camera.zoom_within(map.view, factor, anchor, floor);
        map.kick(cx);
    }
}

#[derive(Clone, Copy)]
pub(super) enum LabelHit {
    Node(Rect, usize),
    Caption(Rect),
}

impl LabelHit {
    fn contains(&self, abs: impl Borrow<DVec2>) -> bool {
        let abs = abs.borrow();
        match self {
            Self::Node(area, _) | Self::Caption(area) => area.contains(*abs),
        }
    }
}

pub(super) fn is_dense(layout: &EstateLayout, scale: f32) -> bool {
    layout.node_count() > 5_000 && scale < 0.35
}

pub(super) fn minimum_dot(layout: &EstateLayout, scale: f32) -> f64 {
    if is_dense(layout, scale) { 1.15 } else { 2.0 }
}

pub(super) fn dot_radius(layout: &EstateLayout, node: usize, scale: f32) -> f64 {
    f64::from(layout.radius(node)) * f64::from(scale.min(LARGEST_DOT_SCALE))
}

fn painted_node(
    layout: &EstateLayout,
    view: &ViewTransform,
    at: (f32, f32),
    slop: f32,
    minimum: f32,
) -> Option<usize> {
    let (x, y) = at;
    let node = layout.pick(x, y, slop, minimum)?;
    let point = layout.point(node)?;
    let painted = dot_radius(layout, node, view.scale) / f64::from(view.scale.max(f32::EPSILON));
    let reach = f32_of(painted).max(minimum) + slop;
    ((point[0] - x).hypot(point[1] - y) <= reach).then_some(node)
}

pub(super) fn click_target(map: &EstateMap, abs: DVec2) -> Option<usize> {
    if !map.message.is_empty() {
        return None;
    }
    painted_at(
        map.model.layout(),
        map.view,
        map.map_rect,
        &map.label_hits,
        abs,
    )
}

pub(super) fn painted_at(
    layout: &EstateLayout,
    view: impl Borrow<ViewTransform>,
    map_rect: impl Borrow<Rect>,
    labels: &[LabelHit],
    abs: impl Borrow<DVec2>,
) -> Option<usize> {
    let (view, map_rect, abs) = (view.borrow(), map_rect.borrow(), abs.borrow());
    if let Some(label) = labels.iter().rev().find(|label| label.contains(abs)) {
        return match label {
            LabelHit::Node(_, node) => Some(*node),
            LabelHit::Caption(_) => None,
        };
    }
    let (x, y) = view.to_world(*map_rect, *abs);
    let minimum = f32_of(minimum_dot(layout, view.scale) / f64::from(view.scale.max(f32::EPSILON)));
    painted_node(layout, view, (x, y), 0.0, minimum)
}

pub(super) fn hit(map: &EstateMap, abs: DVec2) -> Option<usize> {
    if !map.message.is_empty() {
        return None;
    }
    if let Some(label) = map
        .label_hits
        .iter()
        .rev()
        .find(|label| label.contains(abs))
    {
        return match label {
            LabelHit::Node(_, node) if map.hover == Some(*node) => Some(*node),
            LabelHit::Node(..) | LabelHit::Caption(_) => None,
        };
    }
    hit_at(map.model.layout(), map.view, map.map_rect, abs)
}

pub(super) fn hit_at(
    layout: &EstateLayout,
    view: impl Borrow<ViewTransform>,
    map_rect: impl Borrow<Rect>,
    abs: impl Borrow<DVec2>,
) -> Option<usize> {
    let (view, map_rect, abs) = (view.borrow(), map_rect.borrow(), abs.borrow());
    let (x, y) = view.to_world(*map_rect, *abs);
    let slop = f32_of(HIT_SLOP / f64::from(view.scale.max(0.01)));
    let painted_minimum =
        f32_of(minimum_dot(layout, view.scale) / f64::from(view.scale.max(f32::EPSILON)));
    let minimum = (painted_minimum - slop).max(0.0);
    painted_node(layout, view, (x, y), slop, minimum)
}
