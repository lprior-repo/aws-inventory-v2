use super::DagView;
use super::edge_hit;
use super::paint_style::{
    ACCENT, RECENT_RING, RECENT_RING_GAP, RECENT_RING_WIDTH, edge_style, mix_rgb, rgb,
};
use super::{segment, text_fit};
use crate::dag::graph::DagNode;
use crate::dag::layout::LayoutRect;
use crate::dag::motion::ease_out_cubic;
use crate::dag::view::{LABEL_MIN_SCALE, f32_of};
use makepad_widgets::{Cx2d, DVec2, Rect, Vec4f, dvec2, vec4};

const NODE_FILL: u32 = 0x1b1e27;
const EXPANDED_MARK: u32 = 0x55d9cb;
const AMBER: u32 = 0xf0b429;

#[derive(Clone, Copy, Debug, Default)]
struct ExploreMark {
    stack: bool,
    expanded: bool,
    pinned: bool,
    found: bool,
}
const NODE_FILL_HOVER: u32 = 0x222736;
const NODE_FILL_SELECTED: u32 = 0x2b3142;
const FALLBACK_ACCENT: u32 = 0x8f98a8;
const CANVAS: u32 = 0x071522;

const MAX_LABELS: usize = 200;
const MAX_OVERVIEW_NODES: usize = 320;
const MAX_OVERVIEW_EDGES: usize = 400;
const MEDIUM_OVERVIEW_NODES: usize = 150;
const MEDIUM_OVERVIEW_EDGES: usize = 190;
const SMALL_OVERVIEW_NODES: usize = 80;
const SMALL_OVERVIEW_EDGES: usize = 100;
pub(super) const SAME_TIER_BEND: f32 = 44.0;
pub(super) const RELATIONSHIP_SAME_TIER_BEND: f32 = 180.0;
const ARROW_GAP: f64 = 2.5;
const LABEL_PAD_X: f64 = 8.0;
const HALO_REACH: f32 = 18.0;
const HALO_SELECTED: f32 = 0.9;
const HALO_HOVER: f32 = 0.55;

#[derive(Clone, Copy)]
struct NodeGeometry {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
}

struct NodeStyle {
    fill: [f32; 3],
    stroke: u32,
    width: f32,
    stroke_alpha: f32,
    alpha: f32,
}

fn as_f32(value: f64) -> f32 {
    f32_of(value)
}

fn grown_rect(geometry: &NodeGeometry, by: f64) -> Rect {
    Rect {
        pos: dvec2(f64::from(geometry.x) - by, f64::from(geometry.y) - by),
        size: dvec2(
            f64::from(geometry.width) + by * 2.0,
            f64::from(geometry.height) + by * 2.0,
        ),
    }
}

const QUIET_EDGE_ALPHA: f32 = 0.25;

const fn label_color(selected: bool, alpha: f32) -> Vec4f {
    if selected {
        vec4(1.0, 1.0, 1.0, alpha)
    } else {
        vec4(0.84, 0.86, 0.91, alpha)
    }
}

fn bezier_box(start: DVec2, control1: DVec2, control2: DVec2, end: DVec2) -> LayoutRect {
    let min_x = start.x.min(control1.x).min(control2.x).min(end.x);
    let max_x = start.x.max(control1.x).max(control2.x).max(end.x);
    let min_y = start.y.min(control1.y).min(control2.y).min(end.y);
    let max_y = start.y.max(control1.y).max(control2.y).max(end.y);
    LayoutRect {
        x: as_f32(min_x),
        y: as_f32(min_y),
        width: as_f32(max_x - min_x),
        height: as_f32(max_y - min_y),
    }
}

impl DagView {
    pub(super) fn paint(&mut self, cx: &mut Cx2d) {
        let visible = self.visible_world();
        self.paint_edge_quads(cx, self.visible_screen());
        self.paint_node_quads(cx, visible);
        self.paint_pulse_quad(cx);
        self.paint_relation_chips(cx);
        self.paint_labels(cx, self.world_bounds(0.0));
        self.paint_relation_text(cx);
    }

    pub(super) fn overview_mode(&self) -> bool {
        if self.graph.grid_layout() {
            return self.view.scale < LABEL_MIN_SCALE;
        }
        let Some(threshold) =
            overview_threshold(self.graph.nodes().len(), self.graph.edges().len())
        else {
            return false;
        };
        overview_below(self.view.scale, threshold)
    }

    fn node_emphasized(&self, index: usize) -> bool {
        self.selection == Some(index)
            || self.focus_node() == Some(index)
            || self.hover == Some(index)
    }

    pub(super) fn edge_selected_or_hovered(&self, from: usize, to: usize) -> bool {
        self.selection
            .is_some_and(|selected| selected == from || selected == to)
            || self
                .hover
                .is_some_and(|hovered| hovered == from || hovered == to)
    }

    pub(super) fn edge_highlighted(&self, from: usize, to: usize, center: Option<usize>) -> bool {
        self.highlight_pair == Some((from, to))
            && (center.is_none() || self.selected_edge.is_none())
    }

    pub(super) fn edge_render_emphasized(
        &self,
        from: usize,
        to: usize,
        chosen: bool,
        on_path: bool,
        highlighted: bool,
    ) -> bool {
        chosen || on_path || highlighted || self.edge_selected_or_hovered(from, to)
    }

    fn focus_mix(&self) -> f32 {
        as_f32(self.focus_fade.value)
    }

    fn paint_edge_quads(&mut self, cx: &mut Cx2d, visible: LayoutRect) {
        self.draw_line.begin_many_instances(cx);
        let overview = self.overview_mode();
        let edge_count = self.dag.edges().len();
        let can_flow = !self.reduced_motion
            && (self.hover.is_some() || self.on_evidence() || self.burst_age.is_some());
        for slot in 0..edge_count {
            let Some(edge) = self.dag.edges().get(slot) else {
                continue;
            };
            let (Some(from), Some(to)) = (self.dag.rect(edge.from), self.dag.rect(edge.to)) else {
                continue;
            };
            let (start, end, forward, bend) = self.routed_anchors(edge.source, from, to);
            let curve = edge_hit::curve(start, end, bend);
            let edge_hit::EdgeCurve {
                control1, control2, ..
            } = curve;
            if !bezier_box(start, control1, control2, end).intersects(visible) {
                continue;
            }
            let center = self.graph.kind_center();
            let (line_width, next_color, emphasized, is_tag) =
                self.edge_paint(edge, slot, overview, center);
            let steps = edge_hit::rendered_steps(
                end.distance(&start),
                bend,
                self.detailed_cards || center.is_some(),
                overview,
                emphasized,
            );
            self.draw_line.phase = self.flow_phase;
            self.draw_line.flow = if can_flow {
                self.edge_flow(edge.from, edge.to)
            } else {
                0.0
            };
            self.stroke_curve(cx, &curve, steps, (line_width, next_color));
            self.draw_line.flow = 0.0;
            if (!overview || emphasized) && !is_tag {
                self.paint_arrow(cx, end, forward, (line_width, next_color));
            }
        }
        self.draw_line.end_many_instances(cx);
    }

    fn paint_arrow(&mut self, cx: &mut Cx2d, end: DVec2, forward: bool, stroke: (f32, Vec4f)) {
        let size = if self.detailed_cards {
            (8.0 * self.view.scale).clamp(8.0, 14.0)
        } else {
            (6.0 * self.view.scale).clamp(6.0, 12.0)
        };
        let direction = if forward { -1.0 } else { 1.0 };
        let base = dvec2(end.x + f64::from(size) * direction, end.y);
        let half = f64::from(size) * 0.5;
        for y in [base.y - half, base.y + half] {
            segment::draw_segment(
                &mut self.draw_line,
                cx,
                self.rect,
                (end, dvec2(base.x, y)),
                stroke,
            );
        }
    }

    fn stroke_curve(
        &mut self,
        cx: &mut Cx2d,
        curve: &edge_hit::EdgeCurve,
        steps: u32,
        (line_width, next_color): (f32, Vec4f),
    ) {
        let point_at =
            |step: u32| edge_hit::bezier_point(curve, f64::from(step) / f64::from(steps));
        let flowing = self.draw_line.flow > 0.0;
        let mut length = 0.0_f64;
        let mut previous = curve.start;
        if flowing {
            for step in 1..=steps {
                let point = point_at(step);
                length += point.distance(&previous);
                previous = point;
            }
        }
        let mut walked = 0.0_f64;
        previous = curve.start;
        for step in 1..=steps {
            let point = point_at(step);
            let piece = if flowing {
                point.distance(&previous)
            } else {
                0.0
            };
            let (along, span) = if length > 0.0 {
                (walked / length, piece / length)
            } else {
                (0.0, 0.0)
            };
            self.draw_line.along = f32_of(along);
            self.draw_line.span = f32_of(span);
            segment::draw_segment(
                &mut self.draw_line,
                cx,
                self.rect,
                (previous, point),
                (line_width, next_color),
            );
            walked += piece;
            previous = point;
        }
    }

    fn edge_paint(
        &self,
        edge: &crate::dag::layout::LayoutEdge,
        slot: usize,
        overview: bool,
        center: Option<usize>,
    ) -> (f32, Vec4f, bool, bool) {
        let selected_neighbor = self.selection.filter(|selected| Some(*selected) != center);
        let (style, style_width) = edge_style(edge, selected_neighbor);
        let is_tag = self
            .graph
            .node(edge.to)
            .is_some_and(|node| node.kind() == crate::dag::graph::NodeKind::Tag);
        let chosen = self.selected_edge == Some(slot);
        let highlighted = self.edge_highlighted(edge.from, edge.to, center);
        let accent_neighbor = selected_neighbor
            .or(self.hover)
            .is_some_and(|node| Some(node) != center && (node == edge.from || node == edge.to));
        let accent = chosen
            || highlighted
            || (center.is_some() && accent_neighbor && self.selected_edge.is_none());
        let color = Self::edge_color(center, edge.to, accent, is_tag, style);
        let (alpha, on_path) = self.edge_emphasis(edge.from, edge.to);
        let emphasized =
            self.edge_render_emphasized(edge.from, edge.to, chosen, on_path, highlighted);
        let quiet = self.graph.quiet_edges() && !emphasized;
        let glow = if on_path { self.focus_mix() } else { 0.0 };
        let [red, green, blue] = if emphasized || on_path {
            mix_rgb(color, 0xe8edf7, glow * 0.45)
        } else {
            rgb(color)
        };
        let grid = self.graph.grid_layout();
        let (inner_alpha, line_width) = edge_style_weights(
            EdgeStyleContext {
                alpha,
                style_width,
                glow,
                grid,
                quiet,
                emphasized,
                overview,
                chosen,
                centered: center.is_some(),
            },
            || self.centered_edge_style(alpha, chosen || highlighted, accent_neighbor),
        );
        let next_color = vec4(red, green, blue, inner_alpha);
        (line_width, next_color, emphasized, is_tag)
    }

    fn edge_color(center: Option<usize>, to: usize, accent: bool, is_tag: bool, style: u32) -> u32 {
        match center {
            _ if accent => AMBER,
            Some(node) if node == to => 0x49c8bb,
            Some(_) => 0x83acff,
            None if is_tag => 0x60bda5,
            None => style,
        }
    }

    fn centered_edge_style(&self, alpha: f32, active: bool, accent_neighbor: bool) -> (f32, f32) {
        let opacity =
            centered_opacity(alpha, active, self.selected_edge.is_some(), accent_neighbor);
        (opacity, if active || accent_neighbor { 2.8 } else { 1.8 })
    }

    fn paint_node_quads(&mut self, cx: &mut Cx2d, visible: LayoutRect) {
        self.draw_node.begin_many_instances(cx);
        let overview = self.overview_mode();
        for column in self.dag.visible_columns(visible) {
            for slot in self.dag.visible_rows(column, visible) {
                self.paint_node_slot(cx, slot, overview);
            }
        }
        self.draw_node.end_many_instances(cx);
    }

    fn paint_node_slot(&mut self, cx: &mut Cx2d, slot: usize, overview: bool) {
        let Some((index, rect)) = self.node_at_slot(slot) else {
            return;
        };
        let geometry = self.node_geometry(rect);
        let style = self.node_style(index);
        let halo = self.halo_strength(index);
        if self
            .graph
            .node(index)
            .is_some_and(DagNode::recently_changed)
        {
            self.paint_recent_ring(cx, &geometry);
        }
        if halo > 0.0 {
            self.paint_halo(cx, &geometry, style.stroke, halo);
        }
        let mark = self.explore_mark(index);
        if mark.stack {
            self.paint_stack_cards(cx, &geometry, style.stroke);
        }
        let (fill, border, border_size, radius) = if overview && !self.node_emphasized(index) {
            let accent = self
                .graph
                .node(index)
                .map_or(FALLBACK_ACCENT, DagNode::accent);
            let [r, g, b] = rgb(accent);
            (
                vec4(r, g, b, self.emphasis(index) * 0.78),
                vec4(0.0, 0.0, 0.0, 0.0),
                0.0,
                0.0,
            )
        } else {
            let [r, g, b] = style.fill;
            let [sr, sg, sb] = rgb(style.stroke);
            (
                vec4(r, g, b, style.alpha),
                vec4(sr, sg, sb, style.stroke_alpha * style.alpha),
                style.width,
                geometry.radius,
            )
        };
        self.draw_node.fill = fill;
        self.draw_node.border = border;
        self.draw_node.border_size = border_size;
        self.draw_node.radius = radius;
        self.draw_node.draw_abs(cx, grown_rect(&geometry, 0.0));
        self.paint_explore_marks(cx, &geometry, mark);
    }

    fn explore_mark(&self, index: usize) -> ExploreMark {
        let Some(id) = self.graph.node(index).map(DagNode::id) else {
            return ExploreMark::default();
        };
        ExploreMark {
            stack: self.marks.stacks.contains_key(id),
            expanded: self.marks.expanded.contains(id),
            pinned: self.marks.pinned.contains(id),
            found: self.marks.found.contains(id),
        }
    }

    fn paint_stack_cards(&mut self, cx: &mut Cx2d, geometry: &NodeGeometry, stroke: u32) {
        let [sr, sg, sb] = rgb(stroke);
        let [fr, fg, fb] = rgb(NODE_FILL);
        for step in [2.0_f32, 1.0] {
            let offset = 4.0 * step;
            let rect = Rect {
                pos: dvec2(
                    f64::from(geometry.x + offset),
                    f64::from(geometry.y - offset),
                ),
                size: dvec2(f64::from(geometry.width), f64::from(geometry.height)),
            };
            self.draw_shape(
                cx,
                rect,
                vec4(fr, fg, fb, 1.0),
                vec4(sr, sg, sb, 0.55),
                1.0,
                geometry.radius,
            );
        }
    }

    fn paint_explore_marks(&mut self, cx: &mut Cx2d, geometry: &NodeGeometry, mark: ExploreMark) {
        let left = f64::from(geometry.x);
        let top = f64::from(geometry.y);
        let right = left + f64::from(geometry.width);
        if mark.found {
            let [r, g, b] = rgb(EXPANDED_MARK);
            let rect = Rect {
                pos: dvec2(left - 4.0, top - 4.0),
                size: dvec2(
                    f64::from(geometry.width) + 8.0,
                    f64::from(geometry.height) + 8.0,
                ),
            };
            self.draw_shape(
                cx,
                rect,
                vec4(0.0, 0.0, 0.0, 0.0),
                vec4(r, g, b, 1.0),
                1.5,
                6.0,
            );
        }
        if mark.expanded {
            let [r, g, b] = rgb(EXPANDED_MARK);
            let rect = Rect {
                pos: dvec2(right - 9.0, top + 5.0),
                size: dvec2(5.0, 5.0),
            };
            self.draw_shape(
                cx,
                rect,
                vec4(r, g, b, 1.0),
                vec4(0.0, 0.0, 0.0, 0.0),
                0.0,
                2.5,
            );
        }
        if mark.pinned {
            let [r, g, b] = rgb(AMBER);
            let head = Rect {
                pos: dvec2(right - 15.0, top + 3.0),
                size: dvec2(7.0, 3.0),
            };
            let stem = Rect {
                pos: dvec2(right - 13.0, top + 6.0),
                size: dvec2(3.0, 8.0),
            };
            self.draw_shape(
                cx,
                head,
                vec4(r, g, b, 1.0),
                vec4(0.0, 0.0, 0.0, 0.0),
                0.0,
                1.0,
            );
            self.draw_shape(
                cx,
                stem,
                vec4(r, g, b, 1.0),
                vec4(0.0, 0.0, 0.0, 0.0),
                0.0,
                1.0,
            );
        }
    }

    fn halo_strength(&self, index: usize) -> f32 {
        halo_strength_for(
            self.selection == Some(index),
            self.hover == Some(index),
            self.marked.get(index).copied().unwrap_or(false),
            as_f32(self.hover_fade.value),
        )
    }

    fn paint_recent_ring(&mut self, cx: &mut Cx2d, geometry: &NodeGeometry) {
        let outer = RECENT_RING_GAP + RECENT_RING_WIDTH;
        let [tr, tg, tb] = rgb(RECENT_RING);
        self.draw_shape(
            cx,
            grown_rect(geometry, outer),
            vec4(tr, tg, tb, 1.0),
            vec4(0.0, 0.0, 0.0, 0.0),
            0.0,
            as_f32(f64::from(geometry.radius) + outer),
        );
        let [cr, cg, cb] = rgb(CANVAS);
        self.draw_shape(
            cx,
            grown_rect(geometry, RECENT_RING_GAP),
            vec4(cr, cg, cb, 1.0),
            vec4(0.0, 0.0, 0.0, 0.0),
            0.0,
            as_f32(f64::from(geometry.radius) + RECENT_RING_GAP),
        );
    }

    fn paint_halo(&mut self, cx: &mut Cx2d, geometry: &NodeGeometry, stroke: u32, strength: f32) {
        let [r, g, b] = rgb(stroke);
        self.draw_node.fill = vec4(r, g, b, 1.0);
        self.draw_node.border = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_node.border_size = 0.0;
        self.draw_node.radius = geometry.radius;
        self.draw_node.halo = strength;
        self.draw_node.halo_reach = HALO_REACH;
        let reach = f64::from(HALO_REACH);
        self.draw_node.draw_abs(cx, grown_rect(geometry, reach));
        self.draw_node.halo = 0.0;
    }

    pub(super) fn edge_anchors(
        &self,
        from: LayoutRect,
        to: LayoutRect,
    ) -> (DVec2, DVec2, bool, f64) {
        let same_tier = (to.x - from.x).abs() < 1.0;
        let forward = !same_tier && to.x > from.x;
        let (sx, sy, tx, ty) = if same_tier {
            (from.right(), from.center_y(), to.right(), to.center_y())
        } else if forward {
            (from.right(), from.center_y(), to.x, to.center_y())
        } else {
            (from.x, from.center_y(), to.right(), to.center_y())
        };
        if same_tier && self.graph.grid_layout() {
            let spread = if from == to { from.height * 0.22 } else { 0.0 };
            let start = self.view.to_screen(self.rect, sx, sy - spread);
            let end = self.view.to_screen(self.rect, tx, ty + spread);
            return (start, end, false, 24.0 * f64::from(self.view.scale));
        }
        let start = self.view.to_screen(self.rect, sx, sy);
        let end = self.view.to_screen(self.rect, tx, ty);
        let inner_end = dvec2(end.x + if forward { -ARROW_GAP } else { ARROW_GAP }, end.y);
        let bend = if same_tier {
            let amount = if self.presentation.relationships() {
                RELATIONSHIP_SAME_TIER_BEND
            } else {
                SAME_TIER_BEND
            };
            f64::from(amount) * f64::from(self.view.scale)
        } else {
            (inner_end.x - start.x) * 0.5
        };
        (start, inner_end, forward, bend)
    }

    fn node_at_slot(&self, slot: usize) -> Option<(usize, LayoutRect)> {
        let &index = self.dag.order().get(slot)?;
        Some((index, self.dag.rect(index)?))
    }

    fn paint_pulse_quad(&mut self, cx: &mut Cx2d) {
        let Some(pulse) = self.pulse else {
            return;
        };
        let Some(rect) = self.dag.rect(pulse.node) else {
            return;
        };
        let t = pulse.progress.clamp(0.0, 1.0);
        let grow = as_f32(ease_out_cubic(t)) * 14.0;
        let fade = as_f32((1.0 - t) * (1.0 - t));
        let geometry = self.node_geometry(rect);
        self.draw_node.begin_many_instances(cx);
        self.draw_shape(
            cx,
            Rect {
                pos: dvec2(f64::from(geometry.x - grow), f64::from(geometry.y - grow)),
                size: dvec2(
                    f64::from(geometry.width + grow * 2.0),
                    f64::from(geometry.height + grow * 2.0),
                ),
            },
            vec4(0.0, 0.0, 0.0, 0.0),
            vec4(0.48, 0.76, 1.0, 0.85 * fade),
            2.0,
            geometry.radius + grow,
        );
        self.draw_node.end_many_instances(cx);
    }

    pub(super) fn draw_shape(
        &mut self,
        cx: &mut Cx2d,
        rect: Rect,
        fill: Vec4f,
        border: Vec4f,
        border_size: f32,
        radius: f32,
    ) {
        self.draw_node.fill = fill;
        self.draw_node.border = border;
        self.draw_node.border_size = border_size;
        self.draw_node.radius = radius;
        self.draw_node.halo = 0.0;
        self.draw_node.draw_abs(cx, rect);
    }

    fn node_geometry(&self, rect: LayoutRect) -> NodeGeometry {
        let top_left = self.view.to_screen(self.rect, rect.x, rect.y);
        NodeGeometry {
            x: as_f32(top_left.x),
            y: as_f32(top_left.y),
            width: as_f32(f64::from(rect.width) * f64::from(self.view.scale)),
            height: as_f32(f64::from(rect.height) * f64::from(self.view.scale)),
            radius: (6.0 * self.view.scale).clamp(2.0, 10.0),
        }
    }

    fn node_style(&self, index: usize) -> NodeStyle {
        let selected = self.selection == Some(index);
        let focused = self.focus_node() == Some(index);
        let hover = if self.hover == Some(index) {
            as_f32(self.hover_fade.value)
        } else {
            0.0
        };
        let grid = self.graph.grid_layout();
        let fill = if selected {
            rgb(NODE_FILL_SELECTED)
        } else if grid {
            mix_rgb(0x102536, 0x26485c, hover)
        } else {
            mix_rgb(NODE_FILL, NODE_FILL_HOVER, hover)
        };
        let accent = self
            .graph
            .node(index)
            .map_or(FALLBACK_ACCENT, DagNode::accent);
        let highlighted = selected || focused || self.graph.kind_center() == Some(index);
        NodeStyle {
            fill,
            stroke: if highlighted { ACCENT } else { accent },
            width: if highlighted {
                2.4
            } else if grid {
                1.6 + 0.8 * hover
            } else {
                1.0 + 0.8 * hover
            },
            stroke_alpha: if highlighted || grid {
                1.0
            } else {
                0.75 + 0.25 * hover
            },
            alpha: self.emphasis(index),
        }
    }

    fn paint_labels(&mut self, cx: &mut Cx2d, visible: LayoutRect) {
        self.drawn_node_labels = 0;
        #[cfg(test)]
        {
            self.clipped_node_titles = 0;
        }
        let full = self.detailed_cards || self.view.scale >= LABEL_MIN_SCALE;
        let font = if self.graph.grid_layout() {
            (10.0 * self.view.scale).clamp(8.5, 10.5)
        } else {
            (10.0 * self.view.scale).clamp(7.5, 10.0)
        };
        self.draw_text.text_style.font_size = font;
        let mut drawn = 0_usize;
        let priority = [self.selection, self.focus_node(), self.hover];
        for (position, &candidate) in priority.iter().enumerate() {
            if let Some(index) = candidate
                && !priority
                    .iter()
                    .take(position)
                    .any(|&prior| prior == candidate)
                && let Some(rect) = self.dag.rect(index)
                && rect.intersects(visible)
                && self.paint_label(cx, index, rect, font)
            {
                drawn = drawn.saturating_add(1);
            }
        }
        if self.overview_mode() || (!full && self.marks.expanded.is_empty()) {
            self.drawn_node_labels = drawn;
            return;
        }
        self.drawn_node_labels = drawn;
        for column in self.dag.visible_columns(visible) {
            if self.drawn_node_labels >= MAX_LABELS {
                break;
            }
            let rows = self.dag.visible_rows(column, visible);
            self.paint_column_labels(cx, rows, &priority, full);
        }
    }

    fn paint_column_labels(
        &mut self,
        cx: &mut Cx2d,
        rows: std::ops::Range<usize>,
        priority: &[Option<usize>],
        full: bool,
    ) {
        let font = self.draw_text.text_style.font_size;
        for slot in rows {
            if self.drawn_node_labels >= MAX_LABELS {
                break;
            }
            if let Some((index, rect)) = self.node_at_slot(slot)
                && !priority.contains(&Some(index))
                && (full || self.label_kept_zoomed_out(index))
                && self.paint_label(cx, index, rect, font)
            {
                self.drawn_node_labels = self.drawn_node_labels.saturating_add(1);
            }
        }
    }

    fn label_kept_zoomed_out(&self, index: usize) -> bool {
        self.graph
            .node(index)
            .is_some_and(|node| self.marks.expanded.contains(node.id()))
    }

    fn title_limit(&self, focused_kinds: bool, room: f64, title_line_height: f64) -> usize {
        title_limit_for(focused_kinds, self.detailed_cards, room, title_line_height)
    }

    fn label_padding(&self, width: f64, grid: bool) -> f64 {
        if self.presentation.relationships() && width < 100.0 {
            4.0
        } else if (grid && width < 140.0) || (self.detailed_cards && width < 180.0) {
            5.0
        } else {
            LABEL_PAD_X
        }
    }

    fn label_fonts(&self, font: f32, height: f64, kind: &str) -> (f32, Option<f32>, f64, usize) {
        let title_font = font.min(as_f32(height / 1.6).max(6.5));
        let kind_font = if self.detailed_cards {
            (title_font * 0.8).clamp(6.5, 8.0)
        } else {
            (title_font * 0.68).clamp(5.0, 7.5)
        };
        let title_line_height = f64::from(title_font) * 1.6;
        let line_height = title_line_height + f64::from(kind_font) * 1.45;
        let focused_kinds = self.graph.kind_center().is_some();
        let show_kind =
            !kind.is_empty() && (focused_kinds || self.view.scale >= 0.78) && height >= line_height;
        let kind_height = if show_kind {
            f64::from(kind_font) * 1.45
        } else {
            0.0
        };
        let room = height - kind_height;
        let limit = self.title_limit(focused_kinds, room, title_line_height);
        (title_font, show_kind.then_some(kind_font), room, limit)
    }

    fn label_parts(label: &str, grid: bool) -> (&str, &str) {
        fn title_text(title: &str, grid: bool) -> &str {
            if grid
                && let Some(inner) =
                    title.strip_prefix(inventory_relationships::tags::TAG_KIND_PREFIX)
            {
                return inner;
            }
            title
        }
        match label.split_once('\n') {
            Some((title, kind)) => (title_text(title, grid), kind),
            None => (title_text(label, grid), ""),
        }
    }

    fn fit_single_title(
        text: &mut makepad_widgets::DrawText,
        cx: &mut Cx2d,
        inner_title: &str,
        text_width: f64,
    ) {
        let full = text_fit::measure(text, cx, inner_title, f64::MAX);
        if full.width > text_width {
            text.font_scale *= as_f32(text_width / full.width)
                .next_down()
                .clamp(2.0 / 3.0, 1.0);
        }
    }

    fn paint_label(&mut self, cx: &mut Cx2d, index: usize, rect: LayoutRect, font: f32) -> bool {
        let Some(node) = self.graph.node(index) else {
            return false;
        };
        let (top_left, width, height) = self.label_metrics(rect);
        let grid = self.graph.grid_layout();
        let pad = self.label_padding(width, grid);
        let text_width = width - pad * 2.0;
        if text_width <= 0.0 {
            return false;
        }
        let (inner_title, kind) = Self::label_parts(node.label(), grid);
        let selected = self.selection == Some(index);
        let alpha = self.emphasis(index);
        let (title_font, kind_font, room, limit) = self.label_fonts(font, height, kind);
        let title_line_height = f64::from(title_font) * 1.6;
        self.draw_text.text_style.font_size = title_font;
        self.draw_text.color = label_color(selected || grid, alpha);
        let original_scale = self.draw_text.font_scale;
        if self.detailed_cards && limit == 1 {
            Self::fit_single_title(&mut self.draw_text, cx, inner_title, text_width);
        }
        let lines = text_fit::title_lines(inner_title, limit, |text, reserve_ellipsis| {
            text_fit::measure_with_ellipsis(&self.draw_text, cx, text, text_width, reserve_ellipsis)
        });
        #[cfg(test)]
        if lines
            .iter()
            .flatten()
            .any(|(_, fit)| fit.fit != text_fit::LabelFit::Whole)
            || lines
                .iter()
                .flatten()
                .map(|(text, _)| text.len())
                .sum::<usize>()
                != inner_title.len()
        {
            self.clipped_node_titles = self.clipped_node_titles.saturating_add(1);
        }
        let count = lines.iter().flatten().count();
        if count == 0 {
            self.draw_text.font_scale = original_scale;
            self.draw_text.text_style.font_size = font;
            return false;
        }
        let title_height = f64::from(u8::try_from(count).unwrap_or(1)) * title_line_height;
        let mut y = top_left.y + (room - title_height) * 0.5;
        let text_x = top_left.x + pad;
        for (line, fit) in lines.into_iter().flatten() {
            text_fit::draw(&mut self.draw_text, cx, dvec2(text_x, y), line, fit);
            y += title_line_height;
        }
        self.draw_text.font_scale = original_scale;
        if let Some(kind_size) = kind_font {
            self.draw_text.text_style.font_size = kind_size;
            self.draw_text.color = label_color(selected, alpha * 0.82);
            let fitted = text_fit::measure(&self.draw_text, cx, kind, text_width);
            text_fit::draw(&mut self.draw_text, cx, dvec2(text_x, y), kind, fitted);
        }
        self.draw_text.text_style.font_size = font;
        true
    }

    fn label_metrics(&self, rect: LayoutRect) -> (DVec2, f64, f64) {
        (
            self.view.to_screen(self.rect, rect.x, rect.y),
            f64::from(rect.width) * f64::from(self.view.scale),
            f64::from(rect.height) * f64::from(self.view.scale),
        )
    }

    pub(super) fn visible_world(&self) -> LayoutRect {
        self.world_bounds(48.0)
    }

    fn world_bounds(&self, margin: f32) -> LayoutRect {
        let min = self.view.to_world(self.rect, self.rect.pos);
        let max = self.view.to_world(
            self.rect,
            dvec2(
                self.rect.pos.x + self.rect.size.x,
                self.rect.pos.y + self.rect.size.y,
            ),
        );
        LayoutRect {
            x: min.0.min(max.0) - margin,
            y: min.1.min(max.1) - margin,
            width: (max.0 - min.0).abs() + margin * 2.0,
            height: (max.1 - min.1).abs() + margin * 2.0,
        }
    }

    fn visible_screen(&self) -> LayoutRect {
        let margin = 16.0;
        LayoutRect {
            x: as_f32(self.rect.pos.x - margin),
            y: as_f32(self.rect.pos.y - margin),
            width: as_f32(self.rect.size.x + margin * 2.0),
            height: as_f32(self.rect.size.y + margin * 2.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::bezier_box;
    use crate::dag::layout::LayoutRect;
    use makepad_widgets::dvec2;

    #[test]
    fn bezier_cull_keeps_edges_visible_between_offscreen_endpoints() {
        let curve = bezier_box(
            dvec2(0.0, 0.0),
            dvec2(180.0, 0.0),
            dvec2(180.0, 100.0),
            dvec2(0.0, 100.0),
        );
        let viewport = LayoutRect {
            x: 125.0,
            y: 40.0,
            width: 20.0,
            height: 20.0,
        };
        assert!(!viewport.contains(0.0, 0.0));
        assert!(!viewport.contains(0.0, 100.0));
        assert!(viewport.contains(135.0, 50.0));
        assert!(curve.intersects(viewport));
    }
}

fn overview_threshold(nodes: usize, edges: usize) -> Option<f32> {
    match () {
        _ if nodes >= MAX_OVERVIEW_NODES || edges >= MAX_OVERVIEW_EDGES => Some(1.15),
        _ if nodes >= MEDIUM_OVERVIEW_NODES || edges >= MEDIUM_OVERVIEW_EDGES => Some(0.98),
        _ if nodes >= SMALL_OVERVIEW_NODES && edges >= SMALL_OVERVIEW_EDGES => Some(0.84),
        _ => None,
    }
}

struct EdgeStyleContext {
    alpha: f32,
    style_width: f32,
    glow: f32,
    grid: bool,
    quiet: bool,
    emphasized: bool,
    overview: bool,
    chosen: bool,
    centered: bool,
}

fn edge_style_weights(
    ctx: EdgeStyleContext,
    centered_style: impl FnOnce() -> (f32, f32),
) -> (f32, f32) {
    let EdgeStyleContext {
        alpha,
        style_width,
        glow,
        grid,
        quiet,
        emphasized,
        overview,
        chosen,
        centered,
    } = ctx;
    match () {
        _ if centered => centered_style(),
        _ if grid && quiet => (alpha * 0.60, 1.3),
        _ if grid && emphasized => (alpha, style_width + 1.0 + glow * 0.9),
        _ if quiet => (alpha * QUIET_EDGE_ALPHA, 0.8),
        _ if overview && !emphasized => (alpha * 0.42, 0.8),
        _ if chosen => (alpha, style_width + 1.6 + glow * 0.9),
        _ => (alpha, style_width + glow * 0.9),
    }
}

fn centered_opacity(alpha: f32, active: bool, selected_edge: bool, accent_neighbor: bool) -> f32 {
    match () {
        _ if active => alpha,
        _ if selected_edge => alpha * 0.35,
        _ if accent_neighbor => alpha * 1.0,
        _ => alpha * 0.82,
    }
}

fn halo_strength_for(selected: bool, hovered: bool, marked: bool, fade: f32) -> f32 {
    match () {
        _ if selected => HALO_SELECTED,
        _ if hovered => HALO_HOVER * fade,
        _ if marked => HALO_HOVER,
        _ => 0.0,
    }
}

fn title_limit_for(
    focused_kinds: bool,
    detailed: bool,
    room: f64,
    title_line_height: f64,
) -> usize {
    match () {
        _ if focused_kinds && room >= title_line_height * 2.0 => 2,
        _ if detailed && room >= title_line_height * 3.0 => 3,
        _ if detailed && room >= title_line_height * 2.0 => 2,
        _ => 1,
    }
}

pub(super) fn overview_below(scale: f32, threshold: f32) -> bool {
    scale < threshold && scale < crate::dag::view::LARGE_LABEL_FIT_SCALE
}

#[cfg(test)]
mod overview_tests {
    use super::overview_below;

    #[test]
    fn given_dense_graph_at_label_floor_when_overview_checked_then_labels_stay() {
        assert!(!overview_below(0.6, 1.15));
    }

    #[test]
    fn given_dense_graph_below_label_floor_when_overview_checked_then_labels_hide() {
        assert!(overview_below(0.5, 1.15));
    }

    #[test]
    fn given_zoom_past_threshold_when_overview_checked_then_labels_stay() {
        assert!(!overview_below(0.9, 0.84));
    }
}
