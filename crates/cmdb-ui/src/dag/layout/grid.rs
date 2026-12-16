//! Grid placement for kind-level maps: nodes take their order from insertion,
//! fill each column top to bottom, and share one fixed node size so every name
//! has room. Columns hold at most `GRID_MAX_ROWS` nodes, and the column count
//! is the smallest that keeps every column that full.

use super::place::Column;
use super::{DagLayout, LayoutRect, MAX_LAYOUT_NODES, NODE_W, PADDING, collect_edges, f32_index};
use crate::dag::graph::DagGraph;

/// Width of one grid node: the layout's node width, which the viewport culls by.
pub const GRID_NODE_W: f32 = NODE_W;
/// Height of one grid node: a title line and a count line.
pub const GRID_NODE_H: f32 = 44.0;
/// Space between columns, where the relation edges run.
pub const GRID_H_GAP: f32 = 36.0;
/// Space between nodes in a column.
pub const GRID_V_GAP: f32 = 10.0;
/// Most nodes in one column.
pub const GRID_MAX_ROWS: usize = 8;

impl DagLayout {
    pub fn grid(graph: &DagGraph) -> Self {
        let node_count = graph.nodes().len().min(MAX_LAYOUT_NODES);
        let dropped_nodes = graph.nodes().len().saturating_sub(node_count);
        if node_count == 0 {
            return Self {
                dropped_nodes,
                ..Self::default()
            };
        }
        // The fewest columns that keep every column at most GRID_MAX_ROWS deep,
        // then the fewest rows that fill those columns evenly.
        let columns = node_count.div_ceil(GRID_MAX_ROWS);
        let rows = node_count.div_ceil(columns);
        let mut rects = Vec::with_capacity(node_count);
        let mut layers = Vec::with_capacity(node_count);
        let mut grid_columns = Vec::with_capacity(columns);
        for index in 0..node_count {
            let column = index.checked_div(rows).unwrap_or(0);
            let row = index.checked_rem(rows).unwrap_or(0);
            rects.push(Some(LayoutRect {
                x: PADDING + f32_index(column) * (GRID_NODE_W + GRID_H_GAP),
                y: PADDING + f32_index(row) * (GRID_NODE_H + GRID_V_GAP),
                width: GRID_NODE_W,
                height: GRID_NODE_H,
            }));
            layers.push(column);
        }
        for column in 0..columns {
            let start = column.saturating_mul(rows);
            grid_columns.push(Column {
                x: PADDING + f32_index(column) * (GRID_NODE_W + GRID_H_GAP),
                slots: start..start.saturating_add(rows).min(node_count),
            });
        }
        let kept = vec![true; graph.edges().len()];
        let (edges, dropped_edges) = collect_edges(graph, node_count, &kept);
        let last_column = f32_index(columns.saturating_sub(1));
        let last_row = f32_index(rows.saturating_sub(1));
        Self {
            rects,
            edges,
            order: (0..node_count).collect(),
            columns: grid_columns,
            layers,
            back_edges: 0,
            dropped_nodes,
            dropped_edges,
            width: PADDING * 2.0 + f32_index(columns) * GRID_NODE_W + last_column * GRID_H_GAP,
            height: PADDING * 2.0 + f32_index(rows) * GRID_NODE_H + last_row * GRID_V_GAP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dag::graph::NodeKind;

    fn graph_of(services: &[(&str, usize)]) -> DagGraph {
        let mut graph = DagGraph::default();
        let mut number = 0_usize;
        for (service, count) in services {
            for _ in 0..*count {
                number = number.saturating_add(1);
                graph.add_node(
                    NodeKind::Other,
                    format!("AWS::{service}::Kind{number}"),
                    format!("Kind {number}"),
                );
            }
        }
        graph
    }

    #[test]
    fn given_forty_one_kinds_when_gridded_then_the_grid_fits_1090_by_780_at_three_quarter_zoom() {
        let layout = DagLayout::grid(&graph_of(&[("EC2", 12), ("S3", 5), ("IAM", 24)]));
        assert!(layout.width() * 0.75 <= 1090.0, "width {}", layout.width());
        assert!(
            layout.height() * 0.75 <= 780.0,
            "height {}",
            layout.height()
        );
    }

    #[test]
    fn given_nodes_when_gridded_then_each_column_fills_top_to_bottom_in_insertion_order() {
        let layout = DagLayout::grid(&graph_of(&[("EC2", 10)]));
        let first = layout.rect(0);
        let second = layout.rect(1);
        let eighth = layout.rect(7);
        let ninth = layout.rect(8);
        assert_eq!(first.map(|rect| rect.x), second.map(|rect| rect.x));
        assert!(second.map(|r| r.y).unwrap_or(0.0) > first.map(|r| r.y).unwrap_or(0.0));
        assert!(eighth.is_some() && ninth.is_some());
        assert!(ninth.map(|r| r.x).unwrap_or(0.0) > first.map(|r| r.x).unwrap_or(0.0));
        assert_eq!(layout.layer(9), Some(1));
    }

    #[test]
    fn given_one_service_when_gridded_then_its_kinds_take_consecutive_slots() {
        let layout = DagLayout::grid(&graph_of(&[("EC2", 5), ("S3", 3)]));
        assert_eq!(layout.order(), &[0, 1, 2, 3, 4, 5, 6, 7]);
        let ec2_columns: Vec<Option<usize>> = (0..5).map(|index| layout.layer(index)).collect();
        assert!(ec2_columns.iter().all(|column| *column == Some(0)));
    }

    #[test]
    fn given_no_nodes_when_gridded_then_the_layout_is_empty() {
        let layout = DagLayout::grid(&DagGraph::default());
        assert_eq!(layout.node_count(), 0);
        assert_eq!(layout.width(), 0.0);
        assert_eq!(layout.height(), 0.0);
    }

    #[test]
    fn given_one_node_when_gridded_then_it_sits_at_the_padding() {
        let layout = DagLayout::grid(&graph_of(&[("EC2", 1)]));
        assert_eq!(
            layout.rect(0).map(|rect| (rect.x, rect.y)),
            Some((PADDING, PADDING))
        );
    }

    #[test]
    fn given_forty_one_nodes_when_gridded_then_every_centre_hit_tests_to_its_own_node()
    -> Result<(), Box<dyn std::error::Error>> {
        let layout = DagLayout::grid(&graph_of(&[("EC2", 12), ("S3", 5), ("IAM", 24)]));
        for index in 0..41 {
            let Some(rect) = layout.rect(index) else {
                return Err(format!("node {index} is not placed").into());
            };
            let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
            assert_eq!(layout.hit_test(x, y), Some(index));
        }
        Ok(())
    }

    #[test]
    fn given_the_same_graph_when_gridded_twice_then_the_layout_is_identical() {
        let graph = graph_of(&[("EC2", 9), ("S3", 4)]);
        assert_eq!(DagLayout::grid(&graph), DagLayout::grid(&graph));
    }
}
