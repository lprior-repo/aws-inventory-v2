use super::DagView;
use super::edge_hit;
use super::paint_style::{
    ACCENT, RECENT_RING, RECENT_RING_GAP, RECENT_RING_WIDTH, edge_style, mix_rgb, rgb,
};
use super::{segment, text_fit};
use crate::dag::layout::LayoutRect;
use crate::dag::motion::ease_out_cubic;
use crate::dag::view::{LABEL_MIN_SCALE, f32_of};
use makepad_widgets::*;

const NODE_FILL: u32 = 0x1b1e27;
/// Teal dot on an expanded node; the rail's accent.
const EXPANDED_MARK: u32 = 0x55d9cb;
/// Amber: pins and the selected relationship.
const AMBER: u32 = 0xf0b429;

/// The explorer marks one drawn node carries.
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
/// The canvas colour, used to cut the gap inside a recent-change ring.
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
/// Screen gap between an arrow tip and its target node, so the tip is never
/// drawn under the node's border.
const ARROW_GAP: f64 = 2.5;
/// Inner horizontal padding of node labels, each side, in screen pixels.
const LABEL_PAD_X: f64 = 8.0;
/// How far a node's glow reaches past its edge, in screen pixels.
const HALO_REACH: f32 = 18.0;
/// Glow strength of the selected node, and of a hovered node at full fade-in.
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

/// The node's box grown by `by` on every side.
fn grown_rect(geometry: NodeGeometry, by: f64) -> Rect {
    Rect {
        pos: dvec2(f64::from(geometry.x) - by, f64::from(geometry.y) - by),
        size: dvec2(
            f64::from(geometry.width) + by * 2.0,
            f64::from(geometry.height) + by * 2.0,
        ),
    }
}

/// Opacity of edges that are not hovered, selected or highlighted on a quiet graph.
const QUIET_EDGE_ALPHA: f32 = 0.25;

fn label_color(selected: bool, alpha: f32) -> Vec4f {
    if selected {
        vec4(1.0, 1.0, 1.0, alpha)
    } else {
        vec4(0.84, 0.86, 0.91, alpha)
    }
}

#[allow(clippy::arithmetic_side_effects)]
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
        self.paint_labels(cx, visible);
        self.paint_relation_text(cx);
    }

    /// Render dense relationship maps as a lightweight overview until the
    /// operator zooms far enough for individual edge treatment to read well.
    pub(super) fn overview_mode(&self) -> bool {
        let nodes = self.graph.nodes().len();
        let edges = self.graph.edges().len();
        let threshold = if nodes >= MAX_OVERVIEW_NODES || edges >= MAX_OVERVIEW_EDGES {
            1.15
        } else if nodes >= MEDIUM_OVERVIEW_NODES || edges >= MEDIUM_OVERVIEW_EDGES {
            0.98
        } else if nodes >= SMALL_OVERVIEW_NODES && edges >= SMALL_OVERVIEW_EDGES {
            0.84
        } else {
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

    fn focus_mix(&self) -> f32 {
        as_f32(self.focus_fade.value)
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_edge_quads(&mut self, cx: &mut Cx2d, visible: LayoutRect) {
        self.draw_line.begin_many_instances(cx);
        let overview = self.overview_mode();
        let edge_count = self.dag.edges().len();
        for slot in 0..edge_count {
            let Some(&edge) = self.dag.edges().get(slot) else {
                continue;
            };
            let (Some(from), Some(to)) = (self.dag.rect(edge.from), self.dag.rect(edge.to)) else {
                continue;
            };
            let (start, end, forward, bend) = self.edge_anchors(from, to);
            let edge_hit::EdgeCurve {
                control1, control2, ..
            } = edge_hit::curve(start, end, bend);
            if !bezier_box(start, control1, control2, end).intersects(visible) {
                continue;
            }
            let (style, style_width) = edge_style(edge, self.selection);
            let is_tag = self
                .graph
                .node(edge.to)
                .is_some_and(|node| node.kind() == crate::dag::graph::NodeKind::Tag);
            let chosen = self.selected_edge == Some(slot);
            let highlighted = self.highlight_pair == Some((edge.from, edge.to));
            let color = if chosen || highlighted {
                AMBER
            } else if is_tag {
                0x60bda5
            } else {
                style
            };
            let (alpha, on_path) = self.edge_emphasis(edge.from, edge.to);
            let emphasized = chosen
                || on_path
                || highlighted
                || self.edge_selected_or_hovered(edge.from, edge.to);
            let quiet = self.graph.quiet_edges() && !emphasized;
            let glow = if on_path { self.focus_mix() } else { 0.0 };
            let paint = if emphasized || on_path {
                mix_rgb(color, 0xe8edf7, glow * 0.45)
            } else {
                rgb(color)
            };
            let alpha = if quiet {
                alpha * QUIET_EDGE_ALPHA
            } else if overview && !emphasized {
                alpha * 0.42
            } else {
                alpha
            };
            let line_width = if (overview || quiet) && !emphasized {
                0.8
            } else if chosen {
                style_width + 1.6 + glow * 0.9
            } else {
                style_width + glow * 0.9
            };
            let color = vec4(paint[0], paint[1], paint[2], alpha);
            let chord = (end - start).length();
            let complexity = chord + bend.abs() * 0.55;
            let steps = if overview && !emphasized {
                4_u32
            } else if overview {
                8
            } else if complexity < 260.0 {
                3
            } else if complexity < 416.0 {
                6
            } else {
                10
            };
            let point_at = |step: u32| {
                let t = f64::from(step) / f64::from(steps);
                let u = 1.0 - t;
                start * (u * u * u)
                    + control1 * (3.0 * u * u * t)
                    + control2 * (3.0 * u * t * t)
                    + end * (t * t * t)
            };
            // Dash placement uses the fraction of the edge's length walked so far.
            let mut length = 0.0_f64;
            let mut previous = start;
            for step in 1..=steps {
                let point = point_at(step);
                length += (point - previous).length();
                previous = point;
            }
            self.draw_line.phase = self.flow_phase;
            self.draw_line.flow = self.edge_flow(edge.from, edge.to);
            let mut walked = 0.0_f64;
            previous = start;
            for step in 1..=steps {
                let point = point_at(step);
                let piece = (point - previous).length();
                let (along, span) = if length > 0.0 {
                    (walked / length, piece / length)
                } else {
                    (0.0, 0.0)
                };
                self.draw_line.along = f32_of(along);
                self.draw_line.span = f32_of(span);
                self.append_line_quad(cx, previous, point, line_width, color);
                walked += piece;
                previous = point;
            }
            self.draw_line.flow = 0.0;
            if (!overview || emphasized) && !is_tag {
                let size = (6.0 * self.view.scale).clamp(6.0, 12.0);
                let direction = if forward { -1.0 } else { 1.0 };
                let base = dvec2(end.x + f64::from(size) * direction, end.y);
                let half = f64::from(size) * 0.5;
                self.append_line_quad(cx, end, dvec2(base.x, base.y - half), line_width, color);
                self.append_line_quad(cx, end, dvec2(base.x, base.y + half), line_width, color);
            }
        }
        self.draw_line.end_many_instances(cx);
    }

    fn append_line_quad(&mut self, cx: &mut Cx2d, a: DVec2, b: DVec2, width: f32, color: Vec4f) {
        segment::draw_segment(&mut self.draw_line, cx, self.rect, (a, b), width, color);
    }

    fn paint_node_quads(&mut self, cx: &mut Cx2d, visible: LayoutRect) {
        self.draw_node.begin_many_instances(cx);
        let overview = self.overview_mode();
        for column in self.dag.visible_columns(visible) {
            for slot in self.dag.visible_rows(column, visible) {
                let Some((index, rect)) = self.node_at_slot(slot) else {
                    continue;
                };
                let geometry = self.node_geometry(rect);
                let style = self.node_style(index);
                let halo = self.halo_strength(index);
                if self
                    .graph
                    .node(index)
                    .is_some_and(|node| node.recently_changed())
                {
                    self.paint_recent_ring(cx, geometry);
                }
                if halo > 0.0 {
                    self.paint_halo(cx, geometry, style.stroke, halo);
                }
                let mark = self.explore_mark(index);
                if mark.stack {
                    self.paint_stack_cards(cx, geometry, style.stroke);
                }
                let (fill, border, border_size, radius) =
                    if overview && !self.node_emphasized(index) {
                        let accent = self
                            .graph
                            .node(index)
                            .map_or(FALLBACK_ACCENT, |node| node.accent());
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
                self.draw_node.draw_abs(
                    cx,
                    Rect {
                        pos: dvec2(f64::from(geometry.x), f64::from(geometry.y)),
                        size: dvec2(f64::from(geometry.width), f64::from(geometry.height)),
                    },
                );
                self.paint_explore_marks(cx, geometry, mark);
            }
        }
        self.draw_node.end_many_instances(cx);
    }

    /// The explorer marks of the node at `index`; a node with no mark gets none.
    fn explore_mark(&self, index: usize) -> ExploreMark {
        let Some(id) = self.graph.node(index).map(|node| node.id()) else {
            return ExploreMark::default();
        };
        ExploreMark {
            stack: self.marks.stacks.contains_key(id),
            expanded: self.marks.expanded.contains(id),
            pinned: self.marks.pinned.contains(id),
            found: self.marks.found.contains(id),
        }
    }

    /// Two outline cards behind a folded stack, stepping up and right, so a
    /// stack reads as more than one node.
    fn paint_stack_cards(&mut self, cx: &mut Cx2d, geometry: NodeGeometry, stroke: u32) {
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

    /// A 5px teal dot for an expanded node and an amber pin for a pinned one, both in
    /// the node's top-right corner.
    fn paint_explore_marks(&mut self, cx: &mut Cx2d, geometry: NodeGeometry, mark: ExploreMark) {
        let left = f64::from(geometry.x);
        let top = f64::from(geometry.y);
        let right = left + f64::from(geometry.width);
        if mark.found {
            // A ring just outside the node: the find box's match.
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

    /// Glow strength of a node: the selection at full strength, a hovered
    /// node as far as its fade-in has reached.
    fn halo_strength(&self, index: usize) -> f32 {
        if self.selection == Some(index) {
            HALO_SELECTED
        } else if self.hover == Some(index) {
            HALO_HOVER * as_f32(self.hover_fade.value)
        } else if self.marked.get(index).copied().unwrap_or(false) {
            HALO_HOVER
        } else {
            0.0
        }
    }

    /// The teal ring of a node changed within a week: a teal rounded box cut
    /// by a canvas-coloured one, leaving a ring 2px outside the border. Drawn
    /// before the node's glow, so a selected node's halo lies over it.
    fn paint_recent_ring(&mut self, cx: &mut Cx2d, geometry: NodeGeometry) {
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

    /// Soft glow behind a node, drawn before the node itself.
    fn paint_halo(&mut self, cx: &mut Cx2d, geometry: NodeGeometry, stroke: u32, strength: f32) {
        let [r, g, b] = rgb(stroke);
        self.draw_node.fill = vec4(r, g, b, 1.0);
        self.draw_node.border = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_node.border_size = 0.0;
        self.draw_node.radius = geometry.radius;
        self.draw_node.halo = strength;
        self.draw_node.halo_reach = HALO_REACH;
        let reach = f64::from(HALO_REACH);
        self.draw_node.draw_abs(
            cx,
            Rect {
                pos: dvec2(f64::from(geometry.x) - reach, f64::from(geometry.y) - reach),
                size: dvec2(
                    f64::from(geometry.width) + reach * 2.0,
                    f64::from(geometry.height) + reach * 2.0,
                ),
            },
        );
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
        let start = self.view.to_screen(self.rect, sx, sy);
        let end = self.view.to_screen(self.rect, tx, ty);
        let end = dvec2(end.x + if forward { -ARROW_GAP } else { ARROW_GAP }, end.y);
        let bend = if same_tier {
            let amount = if self.presentation.relationships() {
                RELATIONSHIP_SAME_TIER_BEND
            } else {
                SAME_TIER_BEND
            };
            f64::from(amount) * f64::from(self.view.scale)
        } else {
            (end.x - start.x) * 0.5
        };
        (start, end, forward, bend)
    }

    fn node_at_slot(&self, slot: usize) -> Option<(usize, LayoutRect)> {
        let &index = self.dag.order().get(slot)?;
        Some((index, self.dag.rect(index)?))
    }

    /// Expanding, fading ring around a freshly selected or focused node.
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
        let fill = if selected {
            rgb(NODE_FILL_SELECTED)
        } else {
            mix_rgb(NODE_FILL, NODE_FILL_HOVER, hover)
        };
        let accent = self
            .graph
            .node(index)
            .map_or(FALLBACK_ACCENT, |node| node.accent());
        let highlighted = selected || focused;
        NodeStyle {
            fill,
            stroke: if highlighted { ACCENT } else { accent },
            width: if highlighted { 2.4 } else { 1.0 + 0.8 * hover },
            stroke_alpha: if highlighted {
                1.0
            } else {
                0.75 + 0.25 * hover
            },
            alpha: self.emphasis(index),
        }
    }

    fn paint_labels(&mut self, cx: &mut Cx2d, visible: LayoutRect) {
        self.drawn_node_labels = 0;
        let full = self.view.scale >= LABEL_MIN_SCALE;
        if !full && self.selection.is_none() && self.marks.expanded.is_empty() {
            return;
        }
        let font = (10.0 * self.view.scale).clamp(6.5, 10.0);
        self.draw_text.text_style.font_size = font;
        let mut drawn = 0;
        'columns: for column in self.dag.visible_columns(visible) {
            for slot in self.dag.visible_rows(column, visible) {
                if drawn >= MAX_LABELS {
                    break 'columns;
                }
                if let Some((index, rect)) = self.node_at_slot(slot)
                    && (full || self.label_kept_zoomed_out(index))
                    && self.paint_label(cx, index, rect, font)
                {
                    drawn = drawn.saturating_add(1);
                }
            }
        }
        self.drawn_node_labels = drawn;
    }

    /// Below the label threshold only the selected node and expanded nodes keep labels.
    fn label_kept_zoomed_out(&self, index: usize) -> bool {
        if self.selection == Some(index) {
            return true;
        }
        self.graph
            .node(index)
            .is_some_and(|node| self.marks.expanded.contains(node.id()))
    }

    fn paint_label(&mut self, cx: &mut Cx2d, index: usize, rect: LayoutRect, font: f32) -> bool {
        if self.overview_mode() && !self.node_emphasized(index) {
            return false;
        }
        let Some(node) = self.graph.node(index) else {
            return false;
        };
        let (top_left, width, height) = self.label_metrics(rect);
        let text_width = width - LABEL_PAD_X * 2.0;
        if text_width <= 0.0 {
            return false;
        }
        let (title, kind) = node.label().split_once('\n').unwrap_or((node.label(), ""));
        let selected = self.selection == Some(index);
        let alpha = self.emphasis(index);
        let title_font = font;
        let kind_font = (title_font * 0.68).clamp(5.0, 7.5);
        let title_line_height = f64::from(title_font) * 1.6;
        let line_height = title_line_height + f64::from(kind_font) * 1.45;
        let show_kind = !kind.is_empty() && self.view.scale >= 0.78 && height >= line_height;
        self.draw_text.text_style.font_size = title_font;
        self.draw_text.color = label_color(selected, alpha);
        let fitted = text_fit::measure(&self.draw_text, cx, title, text_width);
        let title_y = top_left.y
            + (height
                - if show_kind {
                    line_height
                } else {
                    title_line_height
                })
                * 0.5;
        let text_x = top_left.x + LABEL_PAD_X;
        text_fit::draw(
            &mut self.draw_text,
            cx,
            dvec2(text_x, title_y),
            title,
            fitted,
        );
        if show_kind {
            self.draw_text.text_style.font_size = kind_font;
            self.draw_text.color = label_color(selected, alpha * 0.82);
            let fitted = text_fit::measure(&self.draw_text, cx, kind, text_width);
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(text_x, title_y + title_line_height),
                kind,
                fitted,
            );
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
        let min = self.view.to_world(self.rect, self.rect.pos);
        let max = self.view.to_world(
            self.rect,
            dvec2(
                self.rect.pos.x + self.rect.size.x,
                self.rect.pos.y + self.rect.size.y,
            ),
        );
        let margin = 48.0;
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

/// Overview hides labels only below the label floor: at 0.6 and above a dense graph
/// keeps its names, since the framing never goes lower.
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
