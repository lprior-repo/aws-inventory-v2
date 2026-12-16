mod anim;
mod edge_hit;
mod focus;
mod frame_harness;
#[cfg(test)]
mod framing_tests;
mod input;
mod paint;
pub(crate) mod paint_style;
mod relation_labels;
pub(crate) mod segment;
pub(crate) mod text_fit;

use makepad_widgets::*;

use crate::data::Graph as DataGraph;
use crate::explore::canvas::Marks;

use super::builder;
use super::graph::{DagGraph, DagNode};
use super::layout::DagLayout;
use super::motion::{Camera, Fade, Pulse};
use super::relations::{EdgeLabel, relation_labels};
use super::view::{ViewTransform, f32_of};
use focus::Focus;

/// Screen pixels of the graph a drag, fling or zoom always leaves visible.
const PAN_KEEP: f64 = 48.0;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.draw.DrawDagNode = mod.std.set_type_default() do #(DrawDagNode::script_shader(vm)){
        ..mod.draw.DrawQuad
        pixel: fn(){
            // A halo is drawn on a quad inflated by halo_reach px on every side;
            // its glow falls off from the rounded node edge inside that quad.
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
    // `pos.x` runs along the segment and `pos.y` across its width, so a dash
    // at `along + pos.x * span` is placed on the whole edge.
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
    // Dots on a 28px world pitch, panned and zoomed with the camera, over the
    // background colour. The second layer moves at 0.35 of the camera offset.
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

/// The relationship under a selected or clicked edge, as the edge card shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeDetail {
    pub from: String,
    pub to: String,
    pub relation: String,
    pub provenance: String,
}

/// A click on a relationship curve: the drawn edge's index, see `DagView::edge_detail`.
#[derive(Clone, Copy, Debug, Default)]
pub struct DagEdgeAction {
    pub slot: Option<usize>,
}

/// A double-click on a node: the explorer expands it or unfolds its stack.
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
    #[rust]
    graph: DagGraph,
    #[rust]
    dag: DagLayout,
    #[rust]
    view: ViewTransform,
    #[rust]
    selection: Option<usize>,
    /// Index into the drawn edges of the selected relationship, if any. Derived from
    /// `selected_key` after every graph rebuild.
    #[rust]
    selected_edge: Option<usize>,
    /// The selected relationship's identity, which survives rebuilds that move its slot.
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
    /// The node a framing without a selection centres on (the explorer's root).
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
    /// Seconds since the selection or relationship focus last changed,
    /// driving the fading 3-second edge flow; None when neither is set or
    /// that flow has ended.
    #[rust]
    burst_age: Option<f64>,
    /// Explorer marks painted on top of the nodes: expanded, pinned, folded counts.
    #[rust]
    marks: Marks,
    /// The edge drawn at full strength and labelled, as `(from, to)` node indices.
    #[rust]
    highlight_pair: Option<(usize, usize)>,
    /// Nodes drawn with a ring, as a find marks them; empty when none.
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
    /// 0 for a normal node; above 0 the quad is drawn as a soft glow of this strength.
    #[live]
    pub halo: f32,
    /// How many px the halo quad is inflated past the node on each side. Each
    /// caller sets it to the same number it inflates the quad by.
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
    /// Fraction of the edge (0..1) where this segment starts.
    #[live]
    pub along: f32,
    /// Fraction of the edge this segment covers.
    #[live]
    pub span: f32,
    /// 0 for a solid line, 1 for full flow energy.
    #[live]
    pub flow: f32,
    /// Wrapping flow phase in 0..1.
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

    /// The explorer's drawn graph. `keep_camera` leaves the view where it is
    /// after a merge; a new seed reframes the graph.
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
            Presentation::Relationships,
            marks,
            keep_camera,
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

    /// A path or impact result is a new scene, even when it contains exactly
    /// the resources already visible in the neighbourhood.
    pub fn set_evidence(&mut self, cx: &mut Cx, source: &DataGraph) {
        self.apply_dag(
            cx,
            builder::from_relationship_graph(source),
            Presentation::Evidence,
        );
    }

    pub fn set_dag(&mut self, cx: &mut Cx, graph: DagGraph) {
        // A grid map (the schema) draws its relation labels like a relationship map.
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
        self.apply_dag_with(cx, graph, mode, Marks::default(), false);
    }

    fn apply_dag_with(
        &mut self,
        cx: &mut Cx,
        graph: DagGraph,
        mode: Presentation,
        marks: Marks,
        keep_camera: bool,
    ) {
        if self.presentation == mode && self.graph == graph && self.marks == marks {
            return;
        }
        self.presentation = mode;
        self.marks = marks;
        self.framing_anchor = None;
        self.relationship_labels = if mode.relationships() {
            relation_labels(&graph, &vec![true; graph.nodes().len()])
        } else {
            Vec::new()
        };
        let reframe = mode != Presentation::Evidence
            && !self.needs_fit
            && self.rect.size.x >= 1.0
            && self.dag.node_count() > 0;
        self.dag = if graph.grid_layout() {
            DagLayout::grid(&graph)
        } else if self.presentation.relationships() {
            DagLayout::compute_relationship(&graph)
        } else {
            DagLayout::compute(&graph)
        };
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
            // Fit after the evidence toolbar has taken its final size. A glide
            // from the previous graph can leave the new target off screen.
            self.focus = None;
            self.focus_fade = Fade::default();
        } else {
            self.resolve_focus();
        }
        if keep_camera && reframe && self.dag.node_count() > 0 {
            // A merge keeps the camera; the layout moved, the view did not.
        } else if reframe && self.dag.node_count() > 0 {
            self.glide_home(cx);
        } else {
            self.camera.stop();
            self.needs_fit = true;
        }
        self.flow_changed(cx);
        self.redraw(cx);
    }

    pub fn selected_node(&self) -> Option<&DagNode> {
        self.selection.and_then(|index| self.graph.node(index))
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.selected_node().map(DagNode::id)
    }

    /// The selected relationship's drawn index.
    pub fn selected_edge(&self) -> Option<usize> {
        self.selected_edge
    }

    /// Selects or clears a relationship; redraws only when it changes.
    pub fn select_edge(&mut self, cx: &mut Cx, slot: Option<usize>) {
        self.selected_key = slot.and_then(|slot| self.edge_key(slot));
        if self.selected_edge != slot {
            self.selected_edge = slot;
            self.redraw(cx);
        }
    }

    /// Re-finds the selected relationship in the rebuilt graph. When it is no longer
    /// drawn, the selection goes with it.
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

    /// The identity of the drawn edge `slot`.
    fn edge_key(&self, slot: usize) -> Option<edge_hit::EdgeKey> {
        let layout = self.dag.edges().get(slot)?;
        let edge = self.graph.edges().get(layout.source)?;
        Some(edge_hit::EdgeKey {
            from: self.graph.node(edge.from)?.id().to_owned(),
            to: self.graph.node(edge.to)?.id().to_owned(),
            relation: edge.relation.clone(),
        })
    }

    /// Endpoints, relation and provenance of the drawn edge `slot`.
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

    /// The drawn edge under the window point `abs`, within six pixels of its curve.
    pub fn edge_at(&self, abs: DVec2) -> Option<usize> {
        let mut curves = Vec::new();
        let mut slots = Vec::new();
        for (slot, edge) in self.dag.edges().iter().enumerate() {
            let (Some(from), Some(to)) = (self.dag.rect(edge.from), self.dag.rect(edge.to)) else {
                continue;
            };
            // The anchors are already in window coordinates, as the painter draws them.
            let (start, end, _, bend) = self.edge_anchors(from, to);
            curves.push(edge_hit::curve(start, end, bend));
            slots.push(slot);
        }
        edge_hit::nearest_edge(abs, &curves, 6.0).and_then(|index| slots.get(index).copied())
    }

    pub fn select_id(&mut self, cx: &mut Cx, id: &str) -> bool {
        let node = self.graph.index_of(id);
        let Some(node) = node else {
            return false;
        };
        if self.selection == Some(node) {
            return false;
        }
        self.selection = Some(node);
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

    /// Draws the edge between two node indices at full strength, with its label.
    pub fn set_highlight_pair(&mut self, cx: &mut Cx, pair: Option<(usize, usize)>) {
        if self.highlight_pair != pair {
            self.highlight_pair = pair;
            self.redraw(cx);
        }
    }

    /// Rings the nodes at `indices`; an empty slice clears the rings.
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

    pub fn node_count(&self) -> usize {
        self.dag.node_count()
    }

    pub fn edge_count(&self) -> usize {
        self.graph.edges().len()
    }

    pub fn back_edge_count(&self) -> usize {
        self.dag.back_edges()
    }

    pub fn dropped_nodes(&self) -> usize {
        self.graph
            .dropped_nodes()
            .saturating_add(self.dag.dropped_nodes())
    }

    pub fn dropped_edges(&self) -> usize {
        self.graph
            .dropped_edges()
            .saturating_add(self.dag.dropped_edges())
    }
}

impl DagView {
    /// `view`, panned back if it would leave less than `PAN_KEEP` pixels of
    /// the graph on screen.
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
        // Evidence and grid maps keep their whole-graph framing on resize.
        let refit_on_resize =
            self.presentation == Presentation::Evidence || self.graph.grid_layout();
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
