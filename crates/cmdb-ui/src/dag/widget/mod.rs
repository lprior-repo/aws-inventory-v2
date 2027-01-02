mod anim;
mod edge_hit;
mod focus;
mod frame_harness;
#[cfg(test)]
mod framing_tests;
mod input;
mod lanes;
mod paint;
pub(crate) mod paint_style;
mod relation_labels;
pub(crate) mod segment;
pub(crate) mod text_fit;

use makepad_widgets::{
    Apply, Area, Cx, Cx2d, DVec2, DrawAffineQuad, DrawQuad, DrawStep, DrawStepApi, DrawText, Event,
    Layout, LiveId, NextFrame, Rect, Scope, Script, ScriptApply, ScriptDeriveMarker, ScriptHook,
    ScriptMod, ScriptNew, ScriptObject, ScriptObjectRef, ScriptTypeId, ScriptTypeProps,
    ScriptValue, ScriptVm, ScriptVmCx, Size, Vec2f, Vec4f, Walk, Widget, WidgetNode, WidgetRef,
    WidgetRegister, WidgetUid, live_id, register_widget, script_proto_build_c, script_proto_inner,
    script_type_check_c, vec2,
};

use crate::data::Graph as DataGraph;
use crate::explore::canvas::Marks;

use super::builder;
use super::graph::{DagGraph, DagNode};
use super::layout::DagLayout;
use super::motion::{Camera, Fade, Pulse};
use super::relations::{EdgeLabel, relation_labels};
use super::view::{ViewTransform, f32_of};
use focus::Focus;

const PAN_KEEP: f64 = 48.0;

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.draw.DrawDagNode = mod.std.set_type_default() do #(DrawDagNode::script_shader(vm)){
        ..mod.draw.DrawQuad
        pixel: fn(){
            if self.halo > 0.0 {
                let centre = self.rect_size * 0.5
                let half = centre - vec2(self.halo_reach + self.radius)
                let q = abs(self.pos * self.rect_size - centre) - half
                let outside = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - self.radius
                let glow = self.halo * exp(-max(outside, 0.0) / 6.0) * smoothstep(-0.5, 0.5, outside) * (1.0 - smoothstep(self.halo_reach - 6.0, self.halo_reach, outside))
                return vec4(self.fill.rgb * glow, glow)
            }
            let sdf = Sdf2d.viewport(self.pos * self.rect_size)
            sdf.box(0.0, 0.0, self.rect_size.x, self.rect_size.y, self.radius)
            sdf.fill_keep(self.fill)
            if self.border_size > 0.0 { sdf.stroke(self.border, self.border_size) }
            return sdf.result
        }
    }
    mod.draw.DrawDagLine = mod.std.set_type_default() do #(DrawDagLine::script_shader(vm)){
        ..mod.draw.DrawAffineQuad
        pixel: fn(){
            let across = abs(self.pos.y - 0.5) * self.affine_size.y
            let edge = clamp(self.affine_size.y * 0.5 - across + 0.5, 0.0, 1.0)
            let t = fract((self.along + self.pos.x * self.span) * 6.0 - self.phase)
            let dash = smoothstep(0.0, 0.2, t) * (1.0 - smoothstep(0.2, 0.5, t))
            let lit = 0.6 * self.flow * dash
            let rgb = mix(self.color.rgb, vec3(self.color.a), lit)
            return vec4(rgb * edge, self.color.a * edge)
        }
    }
    mod.draw.DrawDagGrid = mod.std.set_type_default() do #(DrawDagGrid::script_shader(vm)){
        ..mod.draw.DrawQuad
        pixel: fn(){
            let pitch = max(28.0 * self.scale, 1.0)
            let near = self.pos * self.rect_size - self.offset
            let far = self.pos * self.rect_size - self.offset * 0.35
            let d_near = length((fract(near / pitch + vec2(0.5)) - vec2(0.5)) * pitch)
            let d_far = length((fract(far / pitch + vec2(0.5)) - vec2(0.5)) * pitch)
            let ink = (1.0 - smoothstep(0.5, 1.5, d_near)) * 0.10 + (1.0 - smoothstep(0.5, 1.5, d_far)) * 0.05
            let fade = smoothstep(0.25, 0.45, self.scale)
            let accent = vec3(0.333, 0.851, 0.796)
            return vec4(mix(self.color.rgb, accent, ink * fade), 1.0)
        }
    }
    mod.widgets.DagViewBase = #(DagView::register_widget(vm))
    mod.widgets.DagView = set_type_default() do mod.widgets.DagViewBase{
        width: Fill
        height: Fill
        draw_bg: mod.draw.DrawDagGrid{ color: mod.tokens.bg }
        draw_node: mod.draw.DrawDagNode{ draw_depth: 2.1 }
        draw_line: mod.draw.DrawDagLine{ draw_depth: 1.9 }
        draw_node +: { draw_depth: 2.1 }
        draw_line +: { draw_depth: 1.9 }
        draw_text +: { color: theme.color_text, draw_depth: 3.0 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DagSelectAction {
    pub id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeDetail {
    pub from: String,
    pub to: String,
    pub relation: String,
    pub provenance: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DagEdgeAction {
    pub slot: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct DagOpenAction {
    pub id: Option<String>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Presentation {
    #[default]
    Hierarchy,
    Relationships,
    Evidence,
}

struct ApplyOptions {
    mode: Presentation,
    marks: Marks,
    keep_camera: bool,
}

impl Presentation {
    fn relationships(self) -> bool {
        self != Self::Hierarchy
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct DagView {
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
    draw_node: DrawDagNode,
    #[live]
    draw_line: DrawDagLine,
    #[live]
    draw_text: DrawText,
    #[rust]
    drawn_node_labels: usize,
    #[cfg(test)]
    #[rust]
    clipped_node_titles: usize,
    #[rust]
    detailed_cards: bool,
    #[rust]
    graph: DagGraph,
    #[rust]
    dag: DagLayout,
    #[rust]
    view: ViewTransform,
    #[rust]
    selection: Option<usize>,
    #[rust]
    selected_edge: Option<usize>,
    #[rust]
    selected_key: Option<edge_hit::EdgeKey>,
    #[rust]
    hover: Option<usize>,
    #[rust]
    drag: Option<DragState>,
    #[rust]
    rect: Rect,
    #[rust]
    needs_fit: bool,
    #[rust]
    fit_whole: bool,
    #[rust]
    framing_anchor: Option<usize>,
    #[rust]
    camera: Camera,
    #[rust]
    reduced_motion: bool,
    #[rust]
    hover_fade: Fade,
    #[rust]
    focus: Option<Focus>,
    #[rust]
    presentation: Presentation,
    #[rust]
    lanes: Vec<lanes::Lane>,
    #[rust]
    relationship_labels: Vec<EdgeLabel>,
    #[rust]
    relation_chips: Vec<relation_labels::PlacedChip>,
    #[rust]
    focus_fade: Fade,
    #[rust]
    pulse: Option<Pulse>,
    #[rust]
    next_frame: NextFrame,
    #[rust]
    last_tick: Option<f64>,
    #[rust]
    tap_id: Option<String>,
    #[rust]
    flow_phase: f32,
    #[rust]
    burst_age: Option<f64>,
    #[rust]
    marks: Marks,
    #[rust]
    highlight_pair: Option<(usize, usize)>,
    #[rust]
    marked: Vec<bool>,
}

#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawDagNode {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub fill: Vec4f,
    #[live]
    pub border: Vec4f,
    #[live]
    pub radius: f32,
    #[live]
    pub border_size: f32,
    #[live]
    pub halo: f32,
    #[live]
    pub halo_reach: f32,
}

#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawDagLine {
    #[deref]
    pub draw_super: DrawAffineQuad,
    #[live]
    pub color: Vec4f,
    #[live]
    pub along: f32,
    #[live]
    pub span: f32,
    #[live]
    pub flow: f32,
    #[live]
    pub phase: f32,
}

#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawDagGrid {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub color: Vec4f,
    #[live]
    pub offset: Vec2f,
    #[live]
    pub scale: f32,
}

#[derive(Clone, Copy, Debug)]
struct DragState {
    start_abs: DVec2,
    start_offset: DVec2,
    moved: f64,
    last_abs: DVec2,
    last_time: f64,
    velocity: DVec2,
}

impl DagView {
    pub fn set_filtered(&mut self, cx: &mut Cx, view: crate::data::FilteredGraph<'_>) {
        let (dag, relationships) = builder::from_filtered(view);
        let mode = if relationships {
            Presentation::Relationships
        } else {
            Presentation::Hierarchy
        };
        self.apply_dag(cx, dag, mode);
    }

    pub fn set_filtered_explored(
        &mut self,
        cx: &mut Cx,
        view: crate::data::FilteredGraph<'_>,
        marks: Marks,
    ) {
        self.apply_dag_with(
            cx,
            builder::from_filtered_relationships(view),
            ApplyOptions {
                mode: Presentation::Relationships,
                marks,
                keep_camera: false,
            },
        );
    }

    pub fn set_explored(
        &mut self,
        cx: &mut Cx,
        source: &DataGraph,
        marks: Marks,
        keep_camera: bool,
    ) {
        self.apply_dag_with(
            cx,
            builder::from_relationship_graph(source),
            ApplyOptions {
                mode: Presentation::Relationships,
                marks,
                keep_camera,
            },
        );
    }

    pub fn set_graph(&mut self, cx: &mut Cx, source: &DataGraph) {
        if builder::relationship_first(source) {
            self.apply_dag(
                cx,
                builder::from_relationship_graph(source),
                Presentation::Relationships,
            );
        } else {
            self.apply_dag(
                cx,
                builder::from_data_graph(source),
                Presentation::Hierarchy,
            );
        }
    }

    pub fn set_evidence(&mut self, cx: &mut Cx, source: &DataGraph) {
        self.apply_dag(
            cx,
            builder::from_relationship_graph(source),
            Presentation::Evidence,
        );
    }

    pub fn set_dag(&mut self, cx: &mut Cx, graph: DagGraph) {
        let mode = if graph.grid_layout()
            || graph.edges().iter().any(|edge| edge.layout && edge.overlay)
        {
            Presentation::Relationships
        } else {
            Presentation::Hierarchy
        };
        self.apply_dag(cx, graph, mode);
    }

    fn apply_dag(&mut self, cx: &mut Cx, graph: DagGraph, mode: Presentation) {
        self.apply_dag_with(
            cx,
            graph,
            ApplyOptions {
                mode,
                marks: Marks::default(),
                keep_camera: false,
            },
        );
    }

    fn apply_dag_with(&mut self, cx: &mut Cx, graph: DagGraph, options: ApplyOptions) {
        let ApplyOptions {
            mode,
            marks,
            keep_camera,
        } = options;
        if self.presentation == mode && self.graph == graph && self.marks == marks {
            return;
        }
        self.presentation = mode;
        self.marks = marks;
        self.framing_anchor = None;
        if !keep_camera {
            self.fit_whole = false;
        }
        self.lanes = lanes::plan(&graph);
        self.relation_chips.clear();
        self.relationship_labels = if graph.kind_center().is_some() {
            graph
                .edges()
                .iter()
                .map(|edge| EdgeLabel {
                    from: edge.from,
                    to: edge.to,
                    text: edge.relation.clone(),
                    anchor: super::relations::LabelAnchor::Middle,
                })
                .collect()
        } else if mode.relationships() {
            relation_labels(&graph, &vec![true; graph.nodes().len()])
        } else {
            Vec::new()
        };
        let reframe = mode != Presentation::Evidence
            && !self.needs_fit
            && self.rect.size.x >= 1.0
            && self.dag.node_count() > 0;
        self.dag = if graph.grid_layout() {
            DagLayout::grid_for_canvas(&graph, &self.rect)
        } else if self.presentation.relationships() {
            DagLayout::compute_relationship(&graph)
        } else {
            DagLayout::compute(&graph)
        };
        self.detailed_cards = mode == Presentation::Relationships
            && !graph.grid_layout()
            && self.dag.expand_small_relationship_cards();
        self.graph = graph;
        self.resolve_selected_edge();
        self.highlight_pair = None;
        self.marked.clear();
        self.selection = None;
        self.burst_age = None;
        self.hover = None;
        self.drag = None;
        self.pulse = None;
        if mode == Presentation::Evidence {
            self.focus = None;
            self.focus_fade = Fade::default();
        } else {
            self.resolve_focus();
        }
        if keep_camera && reframe && self.dag.node_count() > 0 {
        } else if reframe && self.dag.node_count() > 0 {
            self.glide_home(cx);
        } else {
            self.camera.stop();
            self.needs_fit = true;
        }
        self.flow_changed(cx);
        self.redraw(cx);
    }

    #[must_use]
    pub fn selected_node(&self) -> Option<&DagNode> {
        self.selection.and_then(|index| self.graph.node(index))
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected_node().map(DagNode::id)
    }

    #[must_use]
    pub fn selected_edge(&self) -> Option<usize> {
        self.selected_edge
    }

    pub fn select_edge(&mut self, cx: &mut Cx, slot: Option<usize>) {
        self.selected_key = slot.and_then(|inner_slot| self.edge_key(inner_slot));
        if self.selected_edge != slot {
            self.selected_edge = slot;
            self.redraw(cx);
        }
    }

    fn resolve_selected_edge(&mut self) {
        let Some(key) = self.selected_key.clone() else {
            self.selected_edge = None;
            return;
        };
        let slots: Vec<Option<edge_hit::EdgeKey>> = (0..self.dag.edges().len())
            .map(|slot| self.edge_key(slot))
            .collect();
        match edge_hit::find_edge(&slots, &key) {
            Some(slot) => self.selected_edge = Some(slot),
            None => {
                self.selected_edge = None;
                self.selected_key = None;
            }
        }
    }

    fn edge_key(&self, slot: usize) -> Option<edge_hit::EdgeKey> {
        let layout = self.dag.edges().get(slot)?;
        let edge = self.graph.edges().get(layout.source)?;
        Some(edge_hit::EdgeKey {
            from: self.graph.node(edge.from)?.id().to_owned(),
            to: self.graph.node(edge.to)?.id().to_owned(),
            relation: edge.relation.clone(),
        })
    }

    #[must_use]
    pub fn edge_detail(&self, slot: usize) -> Option<EdgeDetail> {
        let key = self.edge_key(slot)?;
        let layout = self.dag.edges().get(slot)?;
        let provenance = self.graph.edges().get(layout.source)?.provenance.clone();
        Some(EdgeDetail {
            from: key.from,
            to: key.to,
            relation: key.relation,
            provenance,
        })
    }

    fn node_at(&self, cx: &Cx, abs: DVec2) -> Option<&DagNode> {
        let area = self.draw_bg.area();
        if !area.is_valid(cx) || !area.clipped_rect(cx).contains(abs) {
            return None;
        }
        self.graph.node(input::hit_node(self, abs)?)
    }

    pub fn node_id_at(&self, cx: &Cx, abs: DVec2) -> Option<&str> {
        self.node_at(cx, abs).map(DagNode::id)
    }

    pub fn resource_at(&self, cx: &Cx, abs: DVec2) -> Option<String> {
        let node = self.node_at(cx, abs)?;
        (node.kind().is_resource() && !crate::explore::canvas::is_stack(node.id()))
            .then(|| node.id().to_owned())
    }

    #[must_use]
    pub fn edge_at(&self, abs: DVec2) -> Option<usize> {
        if let Some(slot) = self.chip_at(abs) {
            return Some(slot);
        }
        let center = self.graph.kind_center();
        let detailed = self.detailed_cards || center.is_some();
        let overview = self.overview_mode();
        let curves = self
            .dag
            .edges()
            .iter()
            .enumerate()
            .filter_map(|(slot, edge)| {
                let (from, to) = (self.dag.rect(edge.from)?, self.dag.rect(edge.to)?);
                let (start, end, _, bend) = self.routed_anchors(edge.source, from, to);
                let chosen = self.selected_edge == Some(slot);
                let highlighted = self.edge_highlighted(edge.from, edge.to, center);
                let (_, on_path) = self.edge_emphasis(edge.from, edge.to);
                let emphasized =
                    self.edge_render_emphasized(edge.from, edge.to, chosen, on_path, highlighted);
                let steps = edge_hit::rendered_steps(
                    end.distance(&start),
                    bend,
                    detailed,
                    overview,
                    emphasized,
                );
                Some((slot, edge_hit::curve(start, end, bend), steps))
            });
        edge_hit::nearest(abs, curves, 6.0)
    }

    pub fn select_id(&mut self, cx: &mut Cx, id: &str) -> bool {
        let node = self.graph.index_of(id);
        let Some(present_node) = node else {
            return false;
        };
        if self.selection == Some(present_node) {
            return false;
        }
        self.selection = Some(present_node);
        self.flow_changed(cx);
        self.redraw(cx);
        true
    }

    pub fn clear_selection(&mut self, cx: &mut Cx) {
        if self.selection.take().is_some() {
            self.flow_changed(cx);
            self.redraw(cx);
        }
    }

    pub fn set_highlight_pair(&mut self, cx: &mut Cx, pair: Option<(usize, usize)>) {
        if self.highlight_pair != pair {
            self.highlight_pair = pair;
            self.redraw(cx);
        }
    }

    pub fn set_marked(&mut self, cx: &mut Cx, indices: &[usize]) {
        let mut marked = vec![false; self.graph.nodes().len()];
        for &index in indices {
            if let Some(slot) = marked.get_mut(index) {
                *slot = true;
            }
        }
        if self.marked != marked {
            self.marked = marked;
            self.redraw(cx);
        }
    }

    #[must_use]
    pub fn node_count(&self) -> usize {
        self.dag.node_count()
    }

    #[must_use]
    pub fn displayed_resources_and_links(&self) -> (usize, usize) {
        let resource = |index| {
            self.graph.node(index).is_some_and(|node| {
                node.kind().is_resource() && !crate::explore::canvas::is_stack(node.id())
            })
        };
        let resources = self
            .dag
            .order()
            .iter()
            .filter(|&&index| resource(index))
            .count();
        let links = self
            .dag
            .edges()
            .iter()
            .filter(|edge| resource(edge.from) && resource(edge.to))
            .count();
        (resources, links)
    }

    #[must_use]
    pub fn edge_count(&self) -> usize {
        self.graph.edges().len()
    }

    #[must_use]
    pub fn back_edge_count(&self) -> usize {
        self.dag.back_edges()
    }

    #[must_use]
    pub fn dropped_nodes(&self) -> usize {
        self.graph
            .dropped_nodes()
            .saturating_add(self.dag.dropped_nodes())
    }

    #[must_use]
    pub fn dropped_edges(&self) -> usize {
        self.graph
            .dropped_edges()
            .saturating_add(self.dag.dropped_edges())
    }
}

impl DagView {
    fn bounded(&self, view: ViewTransform) -> ViewTransform {
        view.kept_in_view(self.rect, self.dag.width(), self.dag.height(), PAN_KEEP)
    }

    pub fn fit_after_resize(&mut self, cx: &mut Cx) {
        self.camera.stop();
        self.needs_fit = true;
        self.redraw(cx);
    }

    fn fit_once(&mut self) {
        if self.needs_fit {
            if self.detailed_cards && self.node_count() > 3 {
                let inset = 2.0 * f64::from(super::view::FIT_MARGIN);
                let aspect =
                    (self.rect.size.x - inset).max(1.0) / (self.rect.size.y - inset).max(1.0);
                self.dag.fit_fan_width(f32_of(aspect));
            }
            self.view = self.home_view();
            self.needs_fit = false;
        }
    }

    fn begin_canvas(&self, cx: &mut Cx2d) {
        cx.begin_turtle(
            Walk {
                abs_pos: Some(self.rect.pos),
                width: Size::Fixed(self.rect.size.x),
                height: Size::Fixed(self.rect.size.y),
                ..Default::default()
            },
            Layout {
                clip_x: true,
                clip_y: true,
                ..Layout::default()
            },
        );
    }
}

impl Widget for DagView {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let previous_rect = self.rect;
        let next_rect = cx.walk_turtle(walk);
        let refit_on_resize = self.presentation.relationships() || self.graph.grid_layout();
        if refit_on_resize
            && previous_rect.size != next_rect.size
            && !self.needs_fit
            && self.view == self.home_view()
        {
            self.needs_fit = true;
            self.camera.stop();
        }
        self.rect = next_rect;
        if self.rect.size.x < 1.0 || self.rect.size.y < 1.0 {
            return DrawStep::done();
        }
        if !self.needs_fit
            && previous_rect.size.x > 1.0
            && previous_rect.size.y > 1.0
            && (previous_rect.size.x != self.rect.size.x
                || previous_rect.size.y != self.rect.size.y)
        {
            self.camera.stop();
            self.view = if self.focused_id().is_some() {
                self.home_view()
            } else {
                self.view.resized(previous_rect, self.rect)
            };
        }
        if self.graph.grid_layout() && self.needs_fit && previous_rect.size != self.rect.size {
            self.dag = DagLayout::grid_for_canvas(&self.graph, &self.rect);
        }
        self.fit_once();
        self.draw_bg.offset = vec2(f32_of(self.view.offset.x), f32_of(self.view.offset.y));
        self.draw_bg.scale = self.view.scale;
        self.draw_bg.draw_abs(cx, self.rect);
        self.begin_canvas(cx);
        self.paint(cx);
        cx.end_turtle();
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        if let Some(frame) = self.next_frame.is_event(event) {
            self.tick(cx, frame.time);
        }
        input::handle_event(self, cx, event);
    }
}
