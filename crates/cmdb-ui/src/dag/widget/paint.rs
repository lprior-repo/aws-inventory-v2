use makepad_widgets::*;

use super::DagView;
use super::paint_style::{ACCENT, clamp_chars, edge_box, edge_style, max_chars, mix_rgb, rgb};
use crate::dag::layout::{LayoutEdge, LayoutRect};
use crate::dag::motion::ease_out_cubic;
use crate::dag::view::{LABEL_MIN_SCALE, f32_of};

const NODE_FILL: u32 = 0x1b1e27;
const NODE_FILL_HOVER: u32 = 0x222736;
const NODE_FILL_SELECTED: u32 = 0x2b3142;
const FALLBACK_ACCENT: u32 = 0x8f98a8;
/// Colour focused lineage edges brighten toward.
const PATH_GLOW: u32 = 0xe8edf7;

const MAX_LABELS: usize = 200;
const MAX_OVERVIEW_NODES: usize = 320;
const MAX_OVERVIEW_EDGES: usize = 400;
const MEDIUM_OVERVIEW_NODES: usize = 150;
const MEDIUM_OVERVIEW_EDGES: usize = 190;
const SMALL_OVERVIEW_NODES: usize = 80;
const SMALL_OVERVIEW_EDGES: usize = 100;
pub(super) const SAME_TIER_BEND: f32 = 44.0;
pub(super) const RELATIONSHIP_SAME_TIER_BEND: f32 = 180.0;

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

fn label_color(selected: bool, alpha: f32) -> Vec4f {
    if selected {
        vec4(1.0, 1.0, 1.0, alpha)
    } else {
        vec4(0.84, 0.86, 0.91, alpha)
    }
}

impl DagView {
    pub(super) fn paint(&mut self, cx: &mut Cx2d) {
        let visible = self.visible_world();
        self.draw_vector.begin();
        self.paint_edges(visible);
        self.paint_nodes(visible);
        self.paint_pulse();
        self.paint_relation_chips();
        self.draw_vector.end(cx);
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
        self.view.scale < threshold
    }

    fn node_emphasized(&self, index: usize) -> bool {
        self.selection == Some(index)
            || self.focus_node() == Some(index)
            || self.hover == Some(index)
    }

    pub(super) fn edge_emphasized(&self, from: usize, to: usize) -> bool {
        self.selection
            .is_some_and(|selected| selected == from || selected == to)
            || self
                .hover
                .is_some_and(|hovered| hovered == from || hovered == to)
            || self.edge_emphasis(from, to).1
    }

    fn focus_mix(&self) -> f32 {
        as_f32(self.focus_fade.value)
    }

    fn paint_edges(&mut self, visible: LayoutRect) {
        for slot in 0..self.dag.edges().len() {
            let Some(&edge) = self.dag.edges().get(slot) else {
                continue;
            };
            let (Some(from), Some(to)) = (self.dag.rect(edge.from), self.dag.rect(edge.to)) else {
                continue;
            };
            if edge_box(from, to).intersects(visible) {
                self.paint_edge(edge, from, to, self.overview_mode());
            }
        }
    }

    fn paint_edge(&mut self, edge: LayoutEdge, from: LayoutRect, to: LayoutRect, overview: bool) {
        let (color, width) = edge_style(edge, self.selection);
        let affiliation = self
            .graph
            .node(edge.to)
            .is_some_and(|node| node.kind() == crate::dag::graph::NodeKind::Tag);
        let color = if affiliation { 0x60bda5 } else { color };
        let (alpha, on_path) = self.edge_emphasis(edge.from, edge.to);
        if overview && !self.edge_emphasized(edge.from, edge.to) {
            let [r, g, b] = rgb(color);
            let (start, end, _, _) = self.edge_anchors(from, to);
            self.draw_vector.set_color(r, g, b, alpha * 0.42);
            self.draw_vector.move_to(as_f32(start.x), as_f32(start.y));
            self.draw_vector.line_to(as_f32(end.x), as_f32(end.y));
            self.draw_vector.stroke(0.8);
            return;
        }
        let glow = if on_path { self.focus_mix() } else { 0.0 };
        let paint = mix_rgb(color, PATH_GLOW, glow * 0.45);
        let width = width + glow * 0.9;
        let (start, end, forward, bend) = self.edge_anchors(from, to);
        self.stroke_edge(start, end, paint, alpha, width, bend);
        if !affiliation {
            let arrow = (6.0 * self.view.scale).clamp(6.0, 12.0);
            self.paint_arrow(end, forward, arrow, paint, alpha);
        }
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
        let bend = if same_tier {
            let amount = if self.relationship_mode {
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

    fn stroke_edge(
        &mut self,
        start: DVec2,
        end: DVec2,
        [r, g, b]: [f32; 3],
        alpha: f32,
        width: f32,
        bend: f64,
    ) {
        let same_tier = (end.x - start.x).abs() < 1.0;
        let second = if same_tier {
            end.x + bend
        } else {
            end.x - bend
        };
        self.draw_vector.set_color(r, g, b, alpha);
        self.draw_vector.move_to(as_f32(start.x), as_f32(start.y));
        self.draw_vector.bezier_to(
            as_f32(start.x + bend),
            as_f32(start.y),
            as_f32(second),
            as_f32(end.y),
            as_f32(end.x),
            as_f32(end.y),
        );
        self.draw_vector.stroke(width);
    }

    fn paint_arrow(
        &mut self,
        tip: DVec2,
        forward: bool,
        size: f32,
        [r, g, b]: [f32; 3],
        alpha: f32,
    ) {
        let direction = if forward { -1.0_f64 } else { 1.0_f64 };
        let base_x = tip.x + f64::from(size) * direction;
        let half = f64::from(size) * 0.5;
        self.draw_vector.set_color(r, g, b, alpha);
        self.draw_vector.move_to(as_f32(tip.x), as_f32(tip.y));
        self.draw_vector
            .line_to(as_f32(base_x), as_f32(tip.y - half));
        self.draw_vector
            .line_to(as_f32(base_x), as_f32(tip.y + half));
        self.draw_vector.close();
        self.draw_vector.fill();
    }

    fn paint_nodes(&mut self, visible: LayoutRect) {
        self.dag.visible_columns(visible).for_each(|column| {
            self.dag.visible_rows(column, visible).for_each(|slot| {
                if let Some((index, rect)) = self.node_at_slot(slot) {
                    self.paint_node(index, rect);
                }
            });
        });
    }

    fn node_at_slot(&self, slot: usize) -> Option<(usize, LayoutRect)> {
        let &index = self.dag.order().get(slot)?;
        Some((index, self.dag.rect(index)?))
    }

    fn paint_node(&mut self, index: usize, rect: LayoutRect) {
        let geometry = self.node_geometry(rect);
        let style = self.node_style(index);
        if self.overview_mode() && !self.node_emphasized(index) {
            let color = self
                .graph
                .node(index)
                .map_or(FALLBACK_ACCENT, |node| node.kind().accent());
            let [r, g, b] = rgb(color);
            self.draw_vector.set_color(r, g, b, style.alpha * 0.78);
            self.draw_vector.rounded_rect(
                geometry.x,
                geometry.y,
                geometry.width,
                geometry.height,
                0.0,
            );
            self.draw_vector.fill();
            return;
        }
        let [r, g, b] = style.fill;
        self.draw_vector.set_color(r, g, b, style.alpha);
        self.trace_node(geometry, 0.0);
        self.draw_vector.fill();
        self.draw_vector
            .set_color_hex(style.stroke, style.stroke_alpha * style.alpha);
        self.trace_node(geometry, 0.0);
        self.draw_vector.stroke(style.width);
    }

    /// Expanding, fading ring around a freshly selected or focused node.
    fn paint_pulse(&mut self) {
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
        self.draw_vector.set_color_hex(ACCENT, 0.85 * fade);
        self.trace_node(geometry, grow);
        self.draw_vector.stroke(2.0);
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
            .map_or(FALLBACK_ACCENT, |node| node.kind().accent());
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

    fn trace_node(&mut self, geometry: NodeGeometry, grow: f32) {
        self.draw_vector.rounded_rect(
            geometry.x - grow,
            geometry.y - grow,
            geometry.width + grow * 2.0,
            geometry.height + grow * 2.0,
            geometry.radius + grow,
        );
    }

    fn paint_labels(&mut self, cx: &mut Cx2d, visible: LayoutRect) {
        self.drawn_node_labels = 0;
        if self.view.scale < LABEL_MIN_SCALE {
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
                    && self.paint_label(cx, index, rect, font)
                {
                    drawn = drawn.saturating_add(1);
                }
            }
        }
        self.drawn_node_labels = drawn;
    }

    fn paint_label(&mut self, cx: &mut Cx2d, index: usize, rect: LayoutRect, font: f32) -> bool {
        if self.overview_mode() && !self.node_emphasized(index) {
            return false;
        }
        let Some(node) = self.graph.node(index) else {
            return false;
        };
        let (top_left, width, height) = self.label_metrics(rect);
        let (title, kind) = node.label().split_once('\n').unwrap_or((node.label(), ""));
        let selected = self.selection == Some(index);
        let alpha = self.emphasis(index);
        let title_font = font;
        let kind_font = (title_font * 0.68).clamp(5.0, 7.5);
        let title_line_height = f64::from(title_font) * 1.6;
        let line_height = title_line_height + f64::from(kind_font) * 1.45;
        let show_kind = !kind.is_empty() && self.view.scale >= 0.78 && height >= line_height;
        let label = clamp_chars(title, max_chars(width, title_font));
        self.draw_text.text_style.font_size = title_font;
        self.draw_text.color = label_color(selected, alpha);
        let title_y = top_left.y
            + (height
                - if show_kind {
                    line_height
                } else {
                    title_line_height
                })
                * 0.5;
        self.draw_text
            .draw_abs(cx, dvec2(top_left.x + 7.0, title_y), label);
        if show_kind {
            let kind_label = clamp_chars(kind, max_chars(width, kind_font));
            self.draw_text.text_style.font_size = kind_font;
            self.draw_text.color = label_color(selected, alpha * 0.82);
            self.draw_text.draw_abs(
                cx,
                dvec2(top_left.x + 7.0, title_y + title_line_height),
                kind_label,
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
}
