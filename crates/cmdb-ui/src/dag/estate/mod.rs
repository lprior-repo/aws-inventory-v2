pub mod chip_window;
mod input;
pub mod layout;
mod layout_worker;
pub mod model;
pub mod views;
mod view_worker;
mod paint;
pub mod scope;
mod tip;

#[cfg(test)]
mod tests;

use makepad_widgets::{
    Apply, Area, Cx, Cx2d, DVec2, DrawStep, DrawStepApi, DrawText, Event, KeyCode, Layout, LiveId,
    MouseCursor, NextFrame, Rect, Scope, Script, ScriptApply, ScriptDeriveMarker, ScriptHook,
    ScriptMod, ScriptNew, ScriptObject, ScriptObjectRef, ScriptTypeId, ScriptTypeProps,
    ScriptValue, ScriptVm, ScriptVmCx, Walk, Widget, WidgetActionCxExt, WidgetNode, WidgetRef,
    WidgetRegister, WidgetUid, dvec2, live_id, register_widget, script_proto_build_c,
    script_proto_inner, script_type_check_c,
};

use self::model::EstateModel;
use crate::dag::motion::{Camera, Fade, frame_step};
use crate::dag::view::ViewTransform;
use crate::dag::widget::paint_style::{
    advance_phase, change_requests_frame, flow_live, keeps_frames, selection_flow,
};
use crate::dag::widget::{DrawDagGrid, DrawDagLine, DrawDagNode};
use crate::data::Estate;

pub use self::model::ServiceEntry;

const PAN_KEEP: f64 = 64.0;
const HOVER_RATE: f64 = 18.0;

makepad_widgets::script_mod! {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstateState<'a> {
    Loading,
    EmptyTags(&'a str),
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

#[derive(Clone, Copy, Debug)]
pub struct EstateDisplayOptions {
    all: bool,
    sample: bool,
    fingerprint: u64,
}

impl EstateDisplayOptions {
    #[must_use]
    pub const fn new(all: bool, sample: bool, fingerprint: u64) -> Self {
        Self {
            all,
            sample,
            fingerprint,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct EstateMapAction {
    pub key: Option<String>,
    pub open: bool,
}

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
    alternate_layout: Option<EstateModel>,
    #[rust]
    layout_worker: layout_worker::LayoutWorker,
    #[rust]
    view_worker: view_worker::ViewWorker,
    #[rust]
    current_view: views::EstateView,
    #[rust]
    view_waiting: bool,
    #[rust]
    view_builds: usize,
    #[rust]
    layout_waiting: bool,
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
    #[rust]
    lit: Vec<bool>,
    #[rust]
    hover_fade: Fade,
    #[rust]
    flow_phase: f32,
    #[rust]
    selection_age: Option<f64>,
    #[rust]
    at_home: bool,
    #[rust]
    placed: Vec<Rect>,
    #[rust]
    label_hits: Vec<input::LabelHit>,
    #[rust]
    pointer: Option<DVec2>,
    #[rust]
    labels: Vec<paint::LabelSlot>,
    #[rust]
    label_bands: paint::LabelBands,
    #[rust]
    drawn_labels: Vec<paint::Placed>,
    #[rust]
    scope: Option<String>,
    #[rust]
    tip_dirty: bool,
    #[rust]
    tip_rest_from: Option<f64>,
    #[rust]
    tip_shown: bool,
    #[rust]
    tip_held: bool,
    #[rust]
    chip_page: usize,
    #[rust]
    home_scope_seeded: bool,
}

fn build_view_model(estate: &Estate, view: views::EstateView, fingerprint: u64) -> EstateModel {
    match view {
        views::EstateView::Estate => EstateModel::build_with_fingerprint(estate, fingerprint),
        views::EstateView::Containment => EstateModel::build_with_fingerprint(&views::containment_estate(estate), fingerprint),
        views::EstateView::EventFlow => EstateModel::build_with_fingerprint(&views::event_flow_estate(estate), fingerprint),
    }
}

fn build_display_model(
    estate: &Estate,
    options: EstateDisplayOptions,
    fingerprint: u64,
) -> EstateModel {
    if !(options.all && !estate.records.is_empty()) && !options.sample {
        return EstateModel::build_with_fingerprint(estate, fingerprint);
    }
    let mut view = Estate {
        nodes: std::sync::Arc::clone(&estate.nodes),
        edges: estate.edges.clone(),
        ..Estate::default()
    };
    if options.sample {
        view.nodes = std::sync::Arc::new(sample_rows(estate));
    }
    EstateModel::build_with_fingerprint(&view, fingerprint)
}

fn sample_rows(estate: &Estate) -> Vec<crate::data::Row> {
    let connected: std::collections::HashSet<_> =
        estate.edges.iter().flat_map(|e| [&e.from, &e.to]).collect();
    let mut rows: Vec<_> = estate.nodes.iter().collect();
    rows.sort_by_cached_key(|row| {
        (
            !connected.contains(&row.key),
            layout::fnv(row.key.as_bytes()),
        )
    });
    rows.into_iter()
        .take(layout::SAMPLE_NODES)
        .cloned()
        .collect()
}

#[must_use]
pub fn empty_tags(query: &str) -> &'static str {
    if query.trim().is_empty() {
        "No tags recorded for these resources"
    } else {
        "No tags match this search"
    }
}

fn estate_message(state: &EstateState<'_>, estate: &Estate) -> String {
    match state {
        EstateState::Loading => "Loading estate…".to_owned(),
        EstateState::EmptyTags(query) => empty_tags(query).to_owned(),
        EstateState::Failed(error) => {
            let mut message = tip::single_line(error);
            crate::data::append_additional_records(&mut message, estate.excluded);
            message
        }
        EstateState::FailedWithUnverified {
            error,
            unknown,
            unreadable,
        } => {
            let mut message = tip::single_line(error);
            message.push_str(&format!(" · {unknown} unknown · {unreadable} unreadable"));
            crate::data::append_additional_records(&mut message, estate.excluded);
            message
        }
        EstateState::Ready if estate.nodes.is_empty() => {
            let mut message = "No deployed resources verified in this snapshot".to_owned();
            crate::data::append_additional_records(&mut message, estate.excluded);
            message
        }
        EstateState::ReadyWithUnverified {
            unknown,
            unreadable,
        } if estate.nodes.is_empty() => {
            let mut message = format!(
                "No deployed resources verified in this snapshot · {unknown} unknown · {unreadable} unreadable"
            );
            crate::data::append_additional_records(&mut message, estate.excluded);
            message
        }
        EstateState::Ready | EstateState::ReadyWithUnverified { .. } => String::new(),
    }
}

impl EstateMap {
    fn replace_model(&mut self, cx: &mut Cx, replacement: EstateModel) -> EstateModel {
        self.alternate_layout = None;
        let selected = self
            .selected
            .and_then(|node| self.model.key(node))
            .map(str::to_owned);
        let old = std::mem::replace(&mut self.model, replacement);
        self.labels.clear();
        self.label_hits.clear();
        self.lit = vec![false; self.model.layout().node_count()];
        self.hover = None;
        self.hover_fade = Fade::default();
        self.drag = None;
        self.selected = selected.and_then(|key| self.model.index_of(&key));
        self.scope = self
            .scope
            .take()
            .filter(|name| scope::is_service(self.model.services(), name));
        if !self.home_scope_seeded {
            let largest = self
                .model
                .largest_service_group()
                .and_then(|group| group.service)
                .and_then(|rank| self.model.services().get(rank));
            if let Some(service) = largest {
                self.home_scope_seeded = true;
                if self.scope.is_none() {
                    self.scope = Some(service.name.clone());
                }
            }
        }
        self.camera.stop();
        self.needs_fit = true;
        self.tip_changed(cx);
        self.redraw(cx);
        old
    }

    pub fn set_view(&mut self, cx: &mut Cx, estate: &Estate, state: EstateState<'_>, view: views::EstateView) -> bool {
        let view_bits = match view {
            views::EstateView::Estate => 0,
            views::EstateView::Containment => 1_u64 << 60,
            views::EstateView::EventFlow => 1_u64 << 61,
        };
        let fingerprint = model::fingerprint(estate) ^ view_bits;
        self.layout_waiting = false;
        self.current_view = view;
        self.message = estate_message(&state, estate);
        if fingerprint == self.model.fingerprint() {
            self.model.refresh_recent(crate::age::now_ms());
            self.redraw(cx);
            return false;
        }
        if let Some(mut built) = self.view_worker.take(fingerprint) {
            built.refresh_recent(crate::age::now_ms());
            self.view_waiting = false;
            self.view_builds += 1;
            self.replace_model(cx, built);
            return true;
        }
        if self.view_worker.submit(estate, view, fingerprint) {
            self.view_waiting = true;
            if self.message.is_empty() && self.model.layout().node_count() == 0 {
                "Laying out the map…".clone_into(&mut self.message);
            }
            self.redraw(cx);
            true
        } else {
            self.view_waiting = false;
            self.message = "Failed to lay out the map".to_owned();
            self.redraw(cx);
            true
        }
    }

    pub fn set_estate(&mut self, cx: &mut Cx, estate: &Estate, state: EstateState<'_>) -> bool {
        let options = EstateDisplayOptions::new(false, false, model::fingerprint(estate));
        self.set_display(cx, estate, state, options)
    }

    pub fn set_display(
        &mut self,
        cx: &mut Cx,
        estate: &Estate,
        state: EstateState<'_>,
        options: EstateDisplayOptions,
    ) -> bool {
        self.current_view = views::EstateView::Estate;
        self.view_waiting = false;
        self.message = estate_message(&state, estate);
        let converted_fingerprint = options.fingerprint
            ^ (u64::from(options.sample) << 63)
            ^ (u64::from(options.all) << 62);
        self.layout_waiting = false;
        if converted_fingerprint == self.model.fingerprint() {
            self.model.refresh_recent(crate::age::now_ms());
            self.redraw(cx);
            return false;
        }
        let ready = self
            .alternate_layout
            .take_if(|cached| cached.fingerprint() == converted_fingerprint)
            .or_else(|| self.layout_worker.take(converted_fingerprint));
        let replacement = if let Some(mut built) = ready {
            built.refresh_recent(crate::age::now_ms());
            built
        } else if estate.nodes.len() > layout_worker::INLINE_LAYOUT_NODES
            && self
                .layout_worker
                .submit(estate, options, converted_fingerprint)
        {
            self.layout_waiting = true;
            if self.message.is_empty() && self.model.layout().node_count() == 0 {
                "Laying out the map…".clone_into(&mut self.message);
            }
            self.redraw(cx);
            return false;
        } else {
            build_display_model(estate, options, converted_fingerprint)
        };
        let old = self.replace_model(cx, replacement);
        if (options.all && old.fingerprint() == (converted_fingerprint ^ (1_u64 << 63)))
            || (crate::data::deployed_only() && !old.layout().edges().is_empty())
        {
            self.alternate_layout = Some(old);
        }
        true
    }

    pub fn layout_finished(&mut self) -> bool {
        self.layout_worker.collect() && self.layout_waiting
    }

    pub fn view_finished(&mut self) -> bool {
        self.view_worker.collect() && self.view_waiting
    }

    #[must_use]
    pub const fn view_waiting(&self) -> bool {
        self.view_waiting
    }

    #[must_use]
    pub const fn view_builds(&self) -> usize {
        self.view_builds
    }

    #[must_use]
    pub const fn current_view(&self) -> views::EstateView {
        self.current_view
    }

    #[must_use]
    pub const fn layout_waiting(&self) -> bool {
        self.layout_waiting
    }

    #[must_use]
    pub const fn model(&self) -> &EstateModel {
        &self.model
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    #[must_use]
    pub fn services(&self) -> &[ServiceEntry] {
        self.model.services()
    }

    #[must_use]
    pub fn scope(&self) -> Option<&str> {
        self.scope.as_deref()
    }

    #[must_use]
    pub fn chip_page(&self) -> usize {
        scope::clamp_page(self.model.services().len(), self.chip_page)
    }

    pub const fn set_chip_page(&mut self, page: usize) {
        self.chip_page = page;
    }

    pub fn reveal_scope(&mut self) {
        let index = self.scope.as_deref().and_then(|name| {
            self.model
                .services()
                .iter()
                .position(|service| service.name == name)
        });
        if let Some(present_index) = index {
            self.chip_page = chip_window::page_of(present_index);
        }
    }

    pub fn set_scope(&mut self, cx: &mut Cx, name: Option<&str>) {
        let scope = name
            .filter(|item_name| {
                self.layout_waiting || scope::is_service(self.model.services(), item_name)
            })
            .map(str::to_owned);
        self.home_scope_seeded |= self.layout_waiting;
        if scope == self.scope {
            return;
        }
        self.home_scope_seeded = true;
        self.scope = scope;
        self.tip_changed(cx);
        self.redraw(cx);
    }

    fn scope_rank(&self) -> Option<usize> {
        self.scope
            .as_deref()
            .and_then(|name| self.model.rank_of_service(name))
    }

    pub fn resource_at(&self, cx: &Cx, abs: DVec2) -> Option<String> {
        let area = self.draw_bg.area();
        if !area.is_valid(cx) || !area.clipped_rect(cx).contains(abs) {
            return None;
        }
        self.model
            .key(input::click_target(self, abs)?)
            .map(str::to_owned)
    }

    #[must_use]
    pub fn selected_key(&self) -> Option<&str> {
        self.selected.and_then(|node| self.model.key(node))
    }

    pub fn select_key(&mut self, cx: &mut Cx, key: Option<&str>) {
        let node = key.and_then(|inner_key| self.model.index_of(inner_key));
        if node != self.selected {
            self.selected = node;
            self.selection_changed(cx);
            self.redraw(cx);
        }
    }

    fn selection_changed(&mut self, cx: &mut Cx) {
        self.selection_age = self.selected.map(|_| 0.0);
        if change_requests_frame(self.reduced_motion, self.selected.is_some()) {
            self.kick(cx);
        }
    }

    pub fn fit(&mut self, cx: &mut Cx) {
        let home = self.home_view();
        self.at_home = true;
        self.move_camera(cx, home);
    }

    pub fn press_key(&mut self, cx: &mut Cx, key: KeyCode) {
        if !cx.has_key_focus(self.draw_bg.area()) {
            input::key_down(self, cx, key);
        }
    }

    pub fn show_key(&mut self, cx: &mut Cx, key: &str) -> bool {
        let Some([x, y]) = self
            .model
            .index_of(key)
            .and_then(|node| self.model.layout().point(node))
        else {
            return false;
        };
        let scale = self.view.scale.max(paint::LABEL_SCALE);
        let centre = ViewTransform {
            scale,
            offset: dvec2(
                self.map_rect.size.x * 0.5 - f64::from(x) * f64::from(scale),
                self.map_rect.size.y * 0.5 - f64::from(y) * f64::from(scale),
            ),
        };
        self.at_home = false;
        let target = self.bounded(&centre);
        self.move_camera(cx, target);
        true
    }

    fn move_camera(&mut self, cx: &mut Cx, target: ViewTransform) {
        self.tip_changed(cx);
        if self.reduced_motion || self.map_rect.size.x < 1.0 {
            self.camera.stop();
            self.view = target;
            self.hover_at_pointer();
            self.redraw(cx);
        } else {
            self.camera.glide_to(self.view, target);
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

    #[must_use]
    pub const fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    fn home_view(&self) -> ViewTransform {
        let layout = self.model.layout();
        let scoped = self
            .scope_rank()
            .and_then(|rank| layout.service_group(rank));
        if let Some(group) = scoped {
            let radius = group.radius;
            return ViewTransform::frame_floored(
                self.map_rect,
                [
                    group.centre[0] - radius,
                    group.centre[1] - radius,
                    radius * 2.0,
                    radius * 2.0,
                ],
                crate::dag::view::MAX_SCALE,
                paint::LABEL_SCALE,
            );
        }
        ViewTransform::fit_within(
            self.map_rect,
            layout.width(),
            layout.height(),
            self.min_scale(),
        )
    }

    fn min_scale(&self) -> f32 {
        let layout = self.model.layout();
        ViewTransform::zoom_floor(&self.map_rect, layout.width(), layout.height())
    }

    fn bounded(&self, view: &ViewTransform) -> ViewTransform {
        let layout = self.model.layout();
        view.kept_in_view(self.map_rect, layout.width(), layout.height(), PAN_KEEP)
    }

    fn kick(&mut self, cx: &mut Cx) {
        self.next_frame = cx.new_next_frame();
    }

    fn tick(&mut self, cx: &mut Cx, time: f64) {
        let dt = frame_step(&mut self.last_tick, time);
        let moving = self.camera.is_active();
        if moving {
            let stepped = self.camera.step(self.view, self.map_rect, dt);
            self.view = self.bounded(&stepped);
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

    fn tip_changed(&mut self, cx: &mut Cx) {
        self.tip_dirty = true;
        self.kick(cx);
    }

    fn hold_tip(&mut self, cx: &mut Cx) {
        self.tip_held = true;
        self.tip_changed(cx);
    }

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

    fn show_tip(&mut self, cx: &mut Cx) {
        let Some(node) = self.hover else {
            return;
        };
        let Some(point) = self.model.layout().point(node) else {
            return;
        };
        let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
        let radius = input::dot_radius(self.model.layout(), node, self.view.scale).max(2.0);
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
}

pub(super) fn relight(
    lit: &mut [bool],
    layout: &layout::EstateLayout,
    old: Option<usize>,
    new: Option<usize>,
) {
    for (node, on) in [(old, false), (new, true)] {
        let Some(present_node) = node else {
            continue;
        };
        if let Some(flag) = lit.get_mut(present_node) {
            *flag = on;
        }
        for &next in layout.neighbours_of(present_node) {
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
        self.map_rect = self.rect;
        let resized = previous.size != self.map_rect.size && previous.size.x > 1.0;
        let refit = self.needs_fit || (resized && self.at_home);
        if refit {
            self.camera.stop();
            self.view = self.home_view();
            self.needs_fit = false;
            self.at_home = true;
        } else if resized {
            self.camera.stop();
            self.view = self.bounded(&self.view.resized(previous, self.map_rect));
        }
        if refit || resized {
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
