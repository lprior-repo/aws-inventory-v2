mod adjacency;
mod grid;
mod order;
mod place;

use std::ops::Range;

use crate::dag::graph::DagGraph;

pub const MAX_LAYOUT_NODES: usize = 2_000;

pub const MAX_LAYERS: usize = 64;

const _: () = assert!(MAX_LAYOUT_NODES <= 65_535);
const _: () = assert!(MAX_LAYERS <= 65_535);

const ORDER_PASSES: usize = 4;

pub const NODE_W: f32 = 160.0;
pub const NODE_H: f32 = 32.0;
pub const H_GAP: f32 = 72.0;
pub const V_GAP: f32 = 8.0;
pub const PADDING: f32 = 20.0;
pub(in crate::dag) const RELATIONSHIP_H_GAP: f32 = 90.0;
const RELATIONSHIP_V_GAP: f32 = 24.0;
pub(crate) const WRAP_ROWS: usize = 14;
const SUB_COLUMN_GAP: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LayoutRect {
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    #[must_use]
    pub fn center_y(self) -> f32 {
        self.y + self.height * 0.5
    }

    #[must_use]
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    fn bottom(self) -> f32 {
        self.y + self.height
    }

    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.x <= other.right()
            && other.x <= self.right()
            && self.y <= other.bottom()
            && other.y <= self.bottom()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutEdge {
    pub from: usize,
    pub to: usize,
    pub back: bool,
    pub overlay: bool,
    pub source: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DagLayout {
    rects: Vec<Option<LayoutRect>>,
    edges: Vec<LayoutEdge>,
    order: Vec<usize>,
    columns: Vec<place::Column>,
    layers: Vec<usize>,
    back_edges: usize,
    dropped_nodes: usize,
    dropped_edges: usize,
    width: f32,
    height: f32,
}

impl DagLayout {
    #[must_use]
    pub fn compute(graph: &DagGraph) -> Self {
        Self::compute_with_spacing(graph, H_GAP, V_GAP)
    }

    #[must_use]
    pub fn compute_relationship(graph: &DagGraph) -> Self {
        Self::compute_with_spacing(graph, RELATIONSHIP_H_GAP, RELATIONSHIP_V_GAP)
    }

    pub(in crate::dag) fn expand_small_relationship_cards(&mut self) -> bool {
        if self.node_count() > crate::explore::FOLD_OVER + 1
            || self.columns.len() != 2
            || self.edges.is_empty()
            || self
                .edges
                .iter()
                .any(|edge| self.layers.get(edge.from) == self.layers.get(edge.to))
        {
            return false;
        }
        if self.node_count() > 3 {
            return self.expand_fan_cards();
        }
        for rect in self.rects.iter_mut().flatten() {
            rect.y = PADDING + (rect.y - PADDING) * 2.0;
            rect.height *= 2.0;
        }
        self.height = PADDING * 2.0 + (self.height - PADDING * 2.0) * 2.0;
        true
    }

    fn expand_fan_cards(&mut self) -> bool {
        if !self.columns.iter().any(|column| column.slots.len() == 1) {
            return false;
        }
        let extra_height = RELATIONSHIP_V_GAP * 0.5;
        for rect in self.rects.iter_mut().flatten() {
            rect.height += extra_height;
        }
        self.height += extra_height;
        self.size_fan_cards(NODE_W * 2.0);
        true
    }

    fn size_fan_cards(&mut self, width: f32) {
        let inner_width = width.clamp(NODE_W * 1.6, NODE_W * 3.5);
        for (index, column) in self.columns.iter_mut().enumerate() {
            column.x = PADDING + f32_index(index) * (inner_width + RELATIONSHIP_H_GAP);
            for node in self.order.get(column.slots.clone()).into_iter().flatten() {
                size_fan_card(&mut self.rects, *node, column.x, inner_width);
            }
        }
        self.width = (PADDING + inner_width) * 2.0 + RELATIONSHIP_H_GAP;
    }

    pub(in crate::dag) fn fit_fan_width(&mut self, aspect: f32) {
        let width = (self.height * aspect - RELATIONSHIP_H_GAP) * 0.5 - PADDING;
        self.size_fan_cards(width);
    }

    fn compute_with_spacing(graph: &DagGraph, h_gap: f32, v_gap: f32) -> Self {
        let node_count = graph.nodes().len().min(MAX_LAYOUT_NODES);
        let dropped_nodes = graph.nodes().len().saturating_sub(node_count);
        if node_count == 0 {
            return Self {
                dropped_nodes,
                ..Self::default()
            };
        }
        Self::placed_with_spacing(graph, node_count, dropped_nodes, h_gap, v_gap)
    }

    #[must_use]
    pub fn placed(graph: &DagGraph, node_count: usize, dropped_nodes: usize) -> Self {
        Self::placed_with_spacing(graph, node_count, dropped_nodes, H_GAP, V_GAP)
    }

    fn placed_with_spacing(
        graph: &DagGraph,
        node_count: usize,
        dropped_nodes: usize,
        h_gap: f32,
        v_gap: f32,
    ) -> Self {
        let out = adjacency::outgoing(graph, node_count);
        let broken = order::break_cycles(&out, graph.edges().len());
        let (edges, dropped_edges) = collect_edges(graph, node_count, &broken.kept);
        let layer_of = order::assign_layers(&out, &broken);
        let adj = adjacency::Adjacency::between_layers(&out, &layer_of);
        let layers = order::order_layers(node_count, &layer_of, &adj);
        let placement = place::place_with_spacing(&layers, node_count, h_gap, v_gap);
        Self {
            rects: placement.rects,
            edges,
            order: placement.order,
            columns: placement.columns,
            layers: layer_of,
            back_edges: broken.back,
            dropped_nodes,
            dropped_edges,
            width: placement.width,
            height: placement.height,
        }
    }

    #[must_use]
    pub fn rect(&self, index: usize) -> Option<LayoutRect> {
        self.rects.get(index).copied().flatten()
    }

    #[must_use]
    pub fn edges(&self) -> &[LayoutEdge] {
        &self.edges
    }

    #[must_use]
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    #[cfg(test)]
    #[must_use]
    pub fn layer(&self, index: usize) -> Option<usize> {
        self.layers.get(index).copied()
    }

    #[must_use]
    pub fn node_count(&self) -> usize {
        self.order.len()
    }

    #[must_use]
    pub fn back_edges(&self) -> usize {
        self.back_edges
    }

    #[must_use]
    pub fn dropped_nodes(&self) -> usize {
        self.dropped_nodes
    }

    #[must_use]
    pub fn dropped_edges(&self) -> usize {
        self.dropped_edges
    }

    #[must_use]
    pub fn width(&self) -> f32 {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> f32 {
        self.height
    }

    #[must_use]
    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        let column = self.columns.partition_point(|column| column.x <= x);
        let resolved_column = self.columns.get(column.checked_sub(1)?)?;
        let nodes = self.order.get(resolved_column.slots.clone())?;
        let row = nodes.partition_point(|&node| self.rect(node).is_some_and(|rect| rect.y <= y));
        let &node = nodes.get(row.checked_sub(1)?)?;
        self.rect(node)?.contains(x, y).then_some(node)
    }

    pub(in crate::dag) fn visible_columns(&self, bounds: LayoutRect) -> Range<usize> {
        let start = self.columns.partition_point(|column| {
            let width = self
                .order
                .get(column.slots.start)
                .and_then(|&node| self.rect(node))
                .map_or(NODE_W, |rect| rect.width);
            column.x + width < bounds.x
        });
        let end = self
            .columns
            .partition_point(|column| column.x <= bounds.right());
        start..end
    }

    pub(in crate::dag) fn visible_rows(&self, column: usize, bounds: LayoutRect) -> Range<usize> {
        let Some(present_column) = self.columns.get(column) else {
            return 0..0;
        };
        let Some(nodes) = self.order.get(present_column.slots.clone()) else {
            return 0..0;
        };
        let bottom = bounds.bottom();
        let head = nodes.first().and_then(|&node| self.rect(node));
        let tail = nodes.last().and_then(|&node| self.rect(node));
        if let Some((present_head, present_tail)) = head.zip(tail) {
            if present_tail.bottom() < bounds.y || bottom < present_head.y {
                return 0..0;
            }
            if present_head.bottom() >= bounds.y && present_tail.y <= bottom {
                return present_column.slots.clone();
            }
        }
        let start = nodes
            .partition_point(|&node| self.rect(node).is_some_and(|rect| rect.bottom() < bounds.y));
        let end =
            nodes.partition_point(|&node| self.rect(node).is_some_and(|rect| rect.y <= bottom));
        present_column.slots.start.saturating_add(start)
            ..present_column.slots.start.saturating_add(end)
    }
}

fn size_fan_card(rects: &mut [Option<LayoutRect>], node: usize, x: f32, width: f32) {
    if let Some(Some(rect)) = rects.get_mut(node) {
        rect.x = x;
        rect.width = width;
    }
}

fn collect_edges(graph: &DagGraph, node_count: usize, kept: &[bool]) -> (Vec<LayoutEdge>, usize) {
    let mut edges = Vec::new();
    let mut dropped = 0_usize;
    for (index, edge) in graph.edges().iter().enumerate() {
        if edge.from >= node_count || edge.to >= node_count {
            dropped = dropped.saturating_add(1);
            continue;
        }
        if let Some(&keep) = kept.get(index) {
            edges.push(LayoutEdge {
                from: edge.from,
                to: edge.to,
                back: !keep,
                overlay: edge.overlay,
                source: index,
            });
        }
    }
    (edges, dropped)
}

fn f32_index(index: usize) -> f32 {
    f32::from(u16::try_from(index).unwrap_or(u16::MAX))
}

#[cfg(test)]
#[path = "property_tests.rs"]
mod property_tests;
