//! The estate map: deployed resources as dots and one line per connected pair,
//! laid out once per estate change and drawn with culling.

pub mod chip_window;
mod input;
pub mod layout;
pub mod model;
mod paint;
pub mod scope;
mod tip;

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

pub use self::model::ServiceEntry;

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
        draw_bg: mod.draw.DrawDagGrid{ color: mod.tokens.bg }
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
    FailedWithUnverified {
        error: &'a str,
        unknown: u64,
        unreadable: u64,
    },
    Ready,
    ReadyWithUnverified {
        unknown: u64,
        unreadable: u64,
    },
}

/// Emitted when a dot is clicked (`open: false`) or double-clicked
/// (`open: true`, show it in Topology).
#[derive(Clone, Debug, Default)]
pub struct EstateMapAction {
    pub key: Option<String>,
    pub open: bool,
}

/// The hover tip over a dot, for the app to show in its shared callout: `Show` carries the
/// dot's screen box and the tip's text once the pointer has rested on it; `Hide` withdraws it
/// on a move, zoom, leave or click.
#[derive(Clone, Debug, Default)]
pub enum EstateTipAction {
    Show {
        rect: Rect,
        text: String,
    },
    #[default]
    Hide,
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
    /// The service the map is scoped to, by name; dots and lines of other
    /// services are dimmed. None shows every service.
    #[rust]
    scope: Option<String>,
    /// The tip's state changed (hover, view, scope, click or estate): the
    /// next frame hides it and restarts the rest clock.
    #[rust]
    tip_dirty: bool,
    /// When the pointer started resting on the hovered dot, from the frame clock.
    #[rust]
    tip_rest_from: Option<f64>,
    /// The tip is showing for the hovered dot.
    #[rust]
    tip_shown: bool,
    /// A click on the hovered dot hid its tip; it stays hidden until the
    /// pointer moves to another dot.
    #[rust]
    tip_held: bool,
    /// The chip page the service chips show, from zero; clamped to the last page when read.
    #[rust]
    chip_page: usize,
}

fn append_excluded(message: &mut String, excluded: u64) {
    if excluded > 0 {
        message.push_str(&format!(" · {excluded} excluded"));
    }
}

fn estate_message(state: EstateState<'_>, estate: &Estate) -> String {
    match state {
        EstateState::Loading => "Loading estate…".to_owned(),
        EstateState::Failed(error) => {
            let mut message = error.to_owned();
            append_excluded(&mut message, estate.excluded);
            message
        }
        EstateState::FailedWithUnverified {
            error,
            unknown,
            unreadable,
        } => {
            let mut message = format!("{error} · {unknown} unknown · {unreadable} unreadable");
            append_excluded(&mut message, estate.excluded);
            message
        }
        EstateState::Ready if estate.nodes.is_empty() => {
            let mut message = "No deployed resources verified in this snapshot".to_owned();
            append_excluded(&mut message, estate.excluded);
            message
        }
        EstateState::ReadyWithUnverified {
            unknown,
            unreadable,
        } if estate.nodes.is_empty() => {
            let mut message = format!(
                "No deployed resources verified in this snapshot · {unknown} unknown · {unreadable} unreadable"
            );
            append_excluded(&mut message, estate.excluded);
            message
        }
        EstateState::ReadyWithUnverified {
            unknown,
            unreadable,
        } => {
            let mut message = format!("{unknown} unknown · {unreadable} unreadable");
            append_excluded(&mut message, estate.excluded);
            message
        }
        EstateState::Ready => String::new(),
    }
}

impl EstateMap {
    /// Take a new estate. Relayouts only when its resources or relationships
    /// changed; returns whether the drawn estate changed.
    pub fn set_estate(&mut self, cx: &mut Cx, estate: &Estate, state: EstateState<'_>) -> bool {
        self.message = estate_message(state, estate);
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
        // A scope whose service fell out of the chips (or out of the estate) clears, so the
        // dimming never outlives the chip the user would click to clear it.
        self.scope = self
            .scope
            .take()
            .filter(|name| scope::is_service(self.model.services(), name));
        self.camera.stop();
        self.needs_fit = true;
        self.tip_changed(cx);
        self.redraw(cx);
        true
    }

    pub fn model(&self) -> &EstateModel {
        &self.model
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// Services by size, the chips' order.
    pub fn services(&self) -> &[ServiceEntry] {
        self.model.services()
    }

    /// The service the map is scoped to, if any.
    pub fn scope(&self) -> Option<&str> {
        self.scope.as_deref()
    }

    /// The chip page shown, clamped to the last page of services.
    pub fn chip_page(&self) -> usize {
        scope::clamp_page(self.model.services().len(), self.chip_page)
    }

    /// Show chip page `page` (clamped when read).
    pub fn set_chip_page(&mut self, page: usize) {
        self.chip_page = page;
    }

    /// Move the chip page to the one holding the scoped service, if there is a scope.
    pub fn reveal_scope(&mut self) {
        let index = self.scope.as_deref().and_then(|name| {
            self.model
                .services()
                .iter()
                .position(|service| service.name == name)
        });
        if let Some(index) = index {
            self.chip_page = chip_window::page_of(index);
        }
    }

    /// Scope the map to the service called `name`, or to every service with
    /// `None`. A name without a service leaves the scope clear.
    pub fn set_scope(&mut self, cx: &mut Cx, name: Option<&str>) {
        let scope = name
            .filter(|name| scope::is_service(self.model.services(), name))
            .map(str::to_owned);
        if scope == self.scope {
            return;
        }
        self.scope = scope;
        self.tip_changed(cx);
        self.redraw(cx);
    }

    /// The rank of the scoped service, when there is one.
    fn scope_rank(&self) -> Option<usize> {
        self.scope
            .as_deref()
            .and_then(|name| self.model.rank_of_service(name))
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
        self.tip_changed(cx);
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
        // The clock reads the camera after this frame's step: the glide's last frame has
        // settled, so a pointer still over a dot starts its rest now.
        let resting = self.tip_step(cx, time, self.camera.is_active());
        if moving || flowing || fading {
            self.redraw(cx);
        }
        if keeps_frames(flowing, self.camera.is_active() || fading || resting) {
            self.kick(cx);
        } else {
            self.last_tick = None;
        }
    }

    /// Note that the tip's inputs changed and ask for a frame to act on it.
    fn tip_changed(&mut self, cx: &mut Cx) {
        self.tip_dirty = true;
        self.kick(cx);
    }

    /// A click on the map: the tip goes and stays down until the pointer
    /// reaches another dot.
    fn hold_tip(&mut self, cx: &mut Cx) {
        self.tip_held = true;
        self.tip_changed(cx);
    }

    /// Runs the tip's clock for one frame. A change or a move hides the tip
    /// and restarts the rest; a rest past the delay shows it. Returns whether
    /// the clock still needs frames.
    fn tip_step(&mut self, cx: &mut Cx, time: f64, moving: bool) -> bool {
        let reset = self.tip_dirty || moving;
        if reset {
            self.tip_dirty = false;
            self.hide_tip(cx);
        }
        let resting = self.hover.is_some() && self.drag.is_none() && !moving && !self.tip_held;
        let step = tip::rest_step(self.tip_rest_from, reset, resting, self.tip_shown, time);
        self.tip_rest_from = step.rest_from;
        if step.show {
            self.show_tip(cx);
        }
        step.keeps_frames
    }

    /// Show the hovered dot's tip beside its screen box.
    fn show_tip(&mut self, cx: &mut Cx) {
        let Some(node) = self.hover else {
            return;
        };
        let Some(point) = self.model.layout().point(node) else {
            return;
        };
        let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
        let radius =
            (f64::from(self.model.layout().radius(node)) * f64::from(self.view.scale)).max(2.0);
        self.tip_shown = true;
        cx.widget_action(
            self.uid,
            EstateTipAction::Show {
                rect: Rect {
                    pos: dvec2(centre.x - radius, centre.y - radius),
                    size: dvec2(radius * 2.0, radius * 2.0),
                },
                text: self.model.tip(node).to_owned(),
            },
        );
    }

    fn hide_tip(&mut self, cx: &mut Cx) {
        if self.tip_shown {
            self.tip_shown = false;
            cx.widget_action(self.uid, EstateTipAction::Hide);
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
        self.tip_held = false;
        self.tip_changed(cx);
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

    /// The map fills the canvas; the service chips sit above it in the app.
    fn split(&mut self, rect: Rect) {
        self.map_rect = rect;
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
            // Painting follows, so no extra redraw is needed; a moved dot
            // under the pointer restarts its tip.
            self.hover_at_pointer();
            self.tip_changed(cx);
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
