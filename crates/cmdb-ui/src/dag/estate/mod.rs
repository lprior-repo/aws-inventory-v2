//! The estate map: deployed resources as dots and one line per connected pair,
//! laid out once per estate change and drawn with culling.

mod input;
pub mod layout;
pub mod model;
mod paint;

#[cfg(test)]
mod tests;

use makepad_widgets::*;

use self::model::EstateModel;
use crate::dag::motion::{Camera, Fade, MAX_STEP};
use crate::dag::view::{MIN_SCALE, ViewTransform};
use crate::dag::widget::paint_style::{
    advance_phase, change_requests_frame, flow_live, keeps_frames, selection_flow,
};
use crate::dag::widget::{DrawDagGrid, DrawDagLine, DrawDagNode};
use crate::data::Estate;

/// Screen pixels of the estate a drag or zoom always leaves visible.
const PAN_KEEP: f64 = 64.0;
/// Hover highlight fade-in rate (1/s), as in the relationship graph.
const HOVER_RATE: f64 = 18.0;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.EstateMapBase = #(EstateMap::register_widget(vm))
    mod.widgets.EstateMap = set_type_default() do mod.widgets.EstateMapBase{
        width: Fill
        height: Fill
        draw_bg: mod.draw.DrawDagGrid{ color: mod.tokens.surface_app }
        draw_dot: mod.draw.DrawDagNode{ draw_depth: 2.1 }
        draw_line: mod.draw.DrawDagLine{ draw_depth: 1.9 }
        draw_dot +: { draw_depth: 2.1 }
        draw_line +: { draw_depth: 1.9 }
        draw_text +: { color: theme.color_text, draw_depth: 3.0 }
    }
}

/// What the estate source currently holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstateState<'a> {
    Loading,
    Failed(&'a str),
    Ready,
}

/// Emitted when a dot is clicked (`open: false`) or double-clicked
/// (`open: true`, show it in Topology).
#[derive(Clone, Debug, Default)]
pub struct EstateMapAction {
    pub key: Option<String>,
    pub open: bool,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    start_abs: DVec2,
    start_offset: DVec2,
    moved: f64,
    last_abs: DVec2,
    last_time: f64,
    velocity: DVec2,
}

#[derive(Script, ScriptHook, Widget)]
pub struct EstateMap {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_bg: DrawDagGrid,
    #[live]
    draw_dot: DrawDagNode,
    #[live]
    draw_line: DrawDagLine,
    #[live]
    draw_text: DrawText,
    #[rust]
    model: EstateModel,
    #[rust]
    message: String,
    #[rust]
    rect: Rect,
    #[rust]
    map_rect: Rect,
    #[rust]
    view: ViewTransform,
    #[rust]
    needs_fit: bool,
    #[rust]
    camera: Camera,
    #[rust]
    next_frame: NextFrame,
    #[rust]
    last_tick: Option<f64>,
    #[rust]
    reduced_motion: bool,
    #[rust]
    drag: Option<Drag>,
    #[rust]
    hover: Option<usize>,
    #[rust]
    selected: Option<usize>,
    /// Neighbours of the hovered dot (and the dot itself), refreshed on hover
    /// change only.
    #[rust]
    lit: Vec<bool>,
    /// Hover highlight fade, 0 (no hover) to 1 (fully lit).
    #[rust]
    hover_fade: Fade,
    /// Wrapping flow phase shared by every lit edge, stepped by the tick.
    #[rust]
    flow_phase: f32,
    /// Seconds since the selection changed, driving its fading edge flow;
    /// None when nothing is selected or that flow has ended.
    #[rust]
    selection_age: Option<f64>,
    /// The view still frames the whole estate (no pan or zoom since the last
    /// fit), so a resize re-fits instead of keeping a stale crop.
    #[rust]
    at_home: bool,
    /// Screen boxes of labels drawn this frame; later labels that would
    /// overlap one are skipped. Reused across frames.
    #[rust]
    placed: Vec<Rect>,
    /// Last pointer position over the map, for re-hitting after the view
    /// moves under a still pointer.
    #[rust]
    pointer: Option<DVec2>,
    /// Every dot in label order with where its name went this frame.
    #[rust]
    labels: Vec<paint::LabelSlot>,
    /// The legend plate over the canvas; empty when there is no legend.
    /// Dots under it are neither labelled nor hit.
    #[rust]
    legend_rect: Rect,
}

impl EstateMap {
    /// Take a new estate. Relayouts only when its resources or relationships
    /// changed; returns whether the drawn estate changed.
    pub fn set_estate(&mut self, cx: &mut Cx, estate: &Estate, state: EstateState<'_>) -> bool {
        self.message = match state {
            EstateState::Loading => "Loading estate…".to_owned(),
            EstateState::Failed(error) => error.to_owned(),
            EstateState::Ready if estate.nodes.is_empty() => {
                "No deployed resources in this sweep.".to_owned()
            }
            EstateState::Ready => String::new(),
        };
        // The fingerprint covers every row (drawn or not), so an unchanged
        // estate never relays out, refits or drops the hover.
        let fingerprint = model::fingerprint(estate);
        if fingerprint == self.model.fingerprint() {
            self.redraw(cx);
            return false;
        }
        let selected = self
            .selected
            .and_then(|node| self.model.key(node))
            .map(str::to_owned);
        self.model = EstateModel::build_with_fingerprint(estate, fingerprint);
        self.lit = vec![false; self.model.layout().node_count()];
        self.hover = None;
        self.hover_fade = Fade::default();
        self.drag = None;
        self.selected = selected.and_then(|key| self.model.index_of(&key));
        self.camera.stop();
        self.needs_fit = true;
        self.redraw(cx);
        true
    }

    pub fn model(&self) -> &EstateModel {
        &self.model
    }

    pub fn selected_key(&self) -> Option<&str> {
        self.selected.and_then(|node| self.model.key(node))
    }

    /// Mirror the app's selection without emitting an action.
    pub fn select_key(&mut self, cx: &mut Cx, key: Option<&str>) {
        let node = key.and_then(|key| self.model.index_of(key));
        if node != self.selected {
            self.selected = node;
            self.selection_changed(cx);
            self.redraw(cx);
        }
    }

    /// Restart the selection's flow after it changed, from the app or the
    /// pointer, and request the frame that runs it unless motion is reduced.
    fn selection_changed(&mut self, cx: &mut Cx) {
        self.selection_age = self.selected.map(|_| 0.0);
        if change_requests_frame(self.reduced_motion, self.selected.is_some()) {
            self.kick(cx);
        }
    }

    /// Frame the whole estate.
    pub fn fit(&mut self, cx: &mut Cx) {
        let home = self.home_view();
        self.at_home = true;
        if self.reduced_motion || self.map_rect.size.x < 1.0 {
            self.camera.stop();
            self.view = home;
            self.hover_at_pointer();
            self.redraw(cx);
        } else {
            self.camera.glide_to(self.view, home);
            self.kick(cx);
        }
    }

    pub fn set_reduced_motion(&mut self, cx: &mut Cx, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.camera.stop();
            self.hover_fade.value = self.hover_fade.target;
            self.next_frame = NextFrame::default();
            self.last_tick = None;
            self.redraw(cx);
        }
    }

    /// Whether animations are suppressed; mirrors the inspector's motion toggle.
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    fn home_view(&self) -> ViewTransform {
        let layout = self.model.layout();
        ViewTransform::fit_within(
            self.map_rect,
            layout.width(),
            layout.height(),
            self.min_scale(),
        )
    }

    /// How far out the map may zoom: the shared floor, or lower when that is
    /// what framing the whole estate takes.
    fn min_scale(&self) -> f32 {
        let layout = self.model.layout();
        ViewTransform::fit_scale(self.map_rect, layout.width(), layout.height())
            .map_or(MIN_SCALE, |fit| fit.min(MIN_SCALE))
    }

    fn bounded(&self, view: ViewTransform) -> ViewTransform {
        let layout = self.model.layout();
        view.kept_in_view(self.map_rect, layout.width(), layout.height(), PAN_KEEP)
    }

    fn kick(&mut self, cx: &mut Cx) {
        self.next_frame = cx.new_next_frame();
    }

    fn tick(&mut self, cx: &mut Cx, time: f64) {
        let dt = self
            .last_tick
            .map_or(1.0 / 60.0, |last| (time - last).clamp(0.0, MAX_STEP));
        self.last_tick = Some(time);
        let moving = self.camera.is_active();
        if moving {
            let stepped = self.camera.step(self.view, self.map_rect, dt);
            self.view = self.bounded(stepped);
            self.hover_at_pointer();
        }
        self.selection_age = self
            .selection_age
            .map(|age| age + dt)
            .filter(|age| selection_flow(*age) > 0.0);
        let flowing = self.flow_active();
        if flowing {
            self.flow_phase = advance_phase(self.flow_phase, dt);
        }
        self.hover_fade.step(HOVER_RATE, dt);
        let fading = !self.hover_fade.settled();
        if moving || flowing || fading {
            self.redraw(cx);
        }
        if keeps_frames(flowing, self.camera.is_active() || fading) {
            self.kick(cx);
        } else {
            self.last_tick = None;
        }
    }

    /// Whether a hovered dot, or a selected dot still in its flow window,
    /// has edges to carry flow. Only then does the tick run the flow phase;
    /// reduced motion never flows.
    fn flow_active(&self) -> bool {
        let layout = self.model.layout();
        let hovering = self.hover.is_some_and(|node| layout.degree(node) > 0);
        let selected = self
            .selected
            .filter(|node| layout.degree(*node) > 0)
            .and(self.selection_age);
        flow_live(hovering, false, selected, self.reduced_motion)
    }

    fn set_hover(&mut self, cx: &mut Cx, node: Option<usize>) {
        if !self.apply_hover(node) {
            return;
        }
        cx.set_cursor(if node.is_some() {
            MouseCursor::Hand
        } else {
            MouseCursor::Grab
        });
        self.redraw(cx);
        if !self.hover_fade.settled() {
            self.kick(cx);
        }
    }

    /// Hover `node` and light its neighbourhood; returns whether it changed.
    fn apply_hover(&mut self, node: Option<usize>) -> bool {
        if node == self.hover {
            return false;
        }
        relight(&mut self.lit, self.model.layout(), self.hover, node);
        self.hover = node;
        self.hover_fade = match node {
            None => Fade::default(),
            Some(_) => Fade {
                value: if self.reduced_motion { 1.0 } else { 0.0 },
                target: 1.0,
            },
        };
        true
    }

    /// Re-hit the dot under the still pointer after the view moved beneath
    /// it (glide, fling, zoom, fit, resize); returns whether hover changed.
    fn hover_at_pointer(&mut self) -> bool {
        let node = match (self.pointer, self.drag) {
            (Some(abs), None) => input::hit(self, abs),
            _ => None,
        };
        self.apply_hover(node)
    }

    fn is_lit(&self, node: usize) -> bool {
        self.lit.get(node).copied().unwrap_or(false)
    }

    /// Split the canvas: on a wide canvas the map frames itself right of the
    /// legend column, though it still draws and pans across the whole
    /// canvas under the compact legend plate. A narrower canvas gives the map
    /// its full width and floats the legend over it; the narrowest drops it.
    fn split(&mut self, rect: Rect) {
        let legend = model::legend_width(&self.model);
        let column = if rect.size.x >= legend * 4.5 {
            legend
        } else {
            0.0
        };
        let plate = if rect.size.x >= legend * 2.5 {
            legend
        } else {
            0.0
        };
        self.map_rect = Rect {
            pos: dvec2(rect.pos.x + column, rect.pos.y),
            size: dvec2((rect.size.x - column).max(0.0), rect.size.y),
        };
        self.legend_rect = paint::legend_rect(rect, plate, self.model.legend().len());
    }
}

/// Move the lit neighbourhood from the `old` hovered dot to the `new` one:
/// afterwards exactly `new` and its neighbours are lit.
pub(super) fn relight(
    lit: &mut [bool],
    layout: &layout::EstateLayout,
    old: Option<usize>,
    new: Option<usize>,
) {
    for (node, on) in [(old, false), (new, true)] {
        let Some(node) = node else {
            continue;
        };
        if let Some(flag) = lit.get_mut(node) {
            *flag = on;
        }
        for &next in layout.neighbours_of(node) {
            if let Some(flag) = lit.get_mut(next) {
                *flag = on;
            }
        }
    }
}

impl Widget for EstateMap {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        self.rect = cx.walk_turtle(walk);
        if self.rect.size.x < 1.0 || self.rect.size.y < 1.0 {
            return DrawStep::done();
        }
        let previous = self.map_rect;
        self.split(self.rect);
        let resized = previous.size != self.map_rect.size && previous.size.x > 1.0;
        let refit = self.needs_fit || (resized && self.at_home);
        if refit {
            self.camera.stop();
            self.view = self.home_view();
            self.needs_fit = false;
            self.at_home = true;
        } else if resized {
            self.camera.stop();
            self.view = self.bounded(self.view.resized(previous, self.map_rect));
        }
        if refit || resized {
            // Painting follows, so no extra redraw is needed.
            self.hover_at_pointer();
        }
        self.paint(cx);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        if let Some(frame) = self.next_frame.is_event(event) {
            self.tick(cx, frame.time);
        }
        input::handle_event(self, cx, event);
    }
}
