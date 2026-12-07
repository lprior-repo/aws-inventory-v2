//! The estate map: every deployed resource as a dot, every relationship as a
//! line, laid out once per estate change and drawn with culling.

mod input;
pub mod layout;
pub mod model;
mod paint;

#[cfg(test)]
mod tests;

use makepad_widgets::*;

use self::model::EstateModel;
use crate::dag::motion::{Camera, MAX_STEP};
use crate::dag::view::ViewTransform;
use crate::dag::widget::{DrawDagLine, DrawDagNode};
use crate::data::Estate;

/// Screen pixels of the estate a drag or zoom always leaves visible.
const PAN_KEEP: f64 = 64.0;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.EstateMapBase = #(EstateMap::register_widget(vm))
    mod.widgets.EstateMap = set_type_default() do mod.widgets.EstateMapBase{
        width: Fill
        height: Fill
        draw_bg +: { color: #071522 }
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
    draw_bg: DrawColor,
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
    #[rust]
    tap_key: Option<String>,
    /// The view still frames the whole estate (no pan or zoom since the last
    /// fit), so a resize re-fits instead of keeping a stale crop.
    #[rust]
    at_home: bool,
    /// Screen boxes of labels drawn this frame; later labels that would
    /// overlap one are skipped. Reused across frames.
    #[rust]
    placed: Vec<Rect>,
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
        let fingerprint = model::fingerprint(estate);
        let unchanged = fingerprint == self.model.fingerprint()
            && self.model.layout().node_count() == estate.nodes.len();
        if unchanged {
            self.redraw(cx);
            return false;
        }
        let selected = self
            .selected
            .and_then(|node| self.model.key(node))
            .map(str::to_owned);
        self.model = EstateModel::build(estate);
        self.lit = vec![false; self.model.layout().node_count()];
        self.hover = None;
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
            self.redraw(cx);
        }
    }

    /// Frame the whole estate.
    pub fn fit(&mut self, cx: &mut Cx) {
        let home = self.home_view();
        self.at_home = true;
        if self.reduced_motion || self.map_rect.size.x < 1.0 {
            self.camera.stop();
            self.view = home;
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
            self.next_frame = NextFrame::default();
            self.last_tick = None;
            self.redraw(cx);
        }
    }

    fn home_view(&self) -> ViewTransform {
        let layout = self.model.layout();
        ViewTransform::fit(self.map_rect, layout.width(), layout.height())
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
        if self.camera.is_active() {
            let stepped = self.camera.step(self.view, self.map_rect, dt);
            self.view = self.bounded(stepped);
            self.redraw(cx);
        }
        if self.camera.is_active() {
            self.kick(cx);
        } else {
            self.last_tick = None;
        }
    }

    fn set_hover(&mut self, cx: &mut Cx, node: Option<usize>) {
        if node == self.hover {
            return;
        }
        if let Some(old) = self.hover {
            self.light(old, false);
        }
        self.hover = node;
        if let Some(new) = node {
            self.light(new, true);
        }
        cx.set_cursor(if node.is_some() {
            MouseCursor::Hand
        } else {
            MouseCursor::Grab
        });
        self.redraw(cx);
    }

    fn light(&mut self, node: usize, on: bool) {
        let Self { model, lit, .. } = self;
        if let Some(flag) = lit.get_mut(node) {
            *flag = on;
        }
        for &next in model.layout().neighbours_of(node) {
            if let Some(flag) = lit.get_mut(next) {
                *flag = on;
            }
        }
    }

    fn is_lit(&self, node: usize) -> bool {
        self.lit.get(node).copied().unwrap_or(false)
    }

    /// Split the canvas into the legend column and the map viewport.
    fn split(&mut self, rect: Rect) {
        let legend = model::legend_width(&self.model);
        let legend = if rect.size.x >= legend * 3.0 {
            legend
        } else {
            0.0
        };
        self.map_rect = Rect {
            pos: dvec2(rect.pos.x + legend, rect.pos.y),
            size: dvec2((rect.size.x - legend).max(0.0), rect.size.y),
        };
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
        if self.needs_fit || (resized && self.at_home) {
            self.camera.stop();
            self.view = self.home_view();
            self.needs_fit = false;
            self.at_home = true;
        } else if resized {
            self.camera.stop();
            self.view = self.bounded(self.view.resized(previous, self.map_rect));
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
