use super::place::Column;
use super::{DagLayout, LayoutRect, MAX_LAYOUT_NODES, NODE_W, PADDING, collect_edges, f32_index};
use crate::dag::graph::DagGraph;
use crate::dag::view::ViewTransform;
use makepad_widgets::Rect;

pub const GRID_NODE_W: f32 = NODE_W;
pub const GRID_NODE_H: f32 = 40.0;
pub const GRID_H_GAP: f32 = 36.0;
pub const GRID_V_GAP: f32 = 10.0;
pub const GRID_MAX_ROWS: usize = 8;

#[derive(Clone, Copy)]
struct Grid {
    columns: usize,
    rows: usize,
    height: f32,
    gap: f32,
}

impl Grid {
    fn size(self) -> (f32, f32) {
        let width = f32_index(self.columns) * (GRID_NODE_W + GRID_H_GAP) - GRID_H_GAP;
        let height = f32_index(self.rows) * (self.height + self.gap) - self.gap;
        (PADDING * 2.0 + width, PADDING * 2.0 + height)
    }

    fn best(nodes: usize, rect: &Rect, height: f32, gap: f32) -> Option<(Self, f32)> {
        (1..=nodes)
            .filter_map(|columns| {
                let rows = nodes.div_ceil(columns);
                if nodes.div_ceil(rows) != columns {
                    return None;
                }
                let grid = Self {
                    columns,
                    rows,
                    height,
                    gap,
                };
                let (width, next_height) = grid.size();
                Some((grid, ViewTransform::fit_scale(*rect, width, next_height)?))
            })
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
    }
}

impl DagLayout {
    pub(in crate::dag) fn grid_for_canvas(graph: &DagGraph, rect: &Rect) -> Self {
        let nodes = graph.nodes().len().min(MAX_LAYOUT_NODES);
        if let Some(center) = graph.kind_center().filter(|&index| index < nodes) {
            return Self::centered_kinds(graph, nodes, center, rect);
        }
        let Some((normal, fit)) = Grid::best(nodes, rect, GRID_NODE_H, GRID_V_GAP) else {
            return Self::grid(graph);
        };
        let grid = best_compact_grid(nodes, rect, &normal, fit);
        Self::place_grid(graph, &grid)
    }
}

fn best_compact_grid(nodes: usize, rect: &Rect, normal: &Grid, fit: f32) -> Grid {
    if fit >= 0.78 {
        return *normal;
    }
    Grid::best(nodes, rect, 26.0, 7.0).map_or(*normal, |(compact, _)| compact)
}

impl DagLayout {
    #[must_use]
    pub fn grid(graph: &DagGraph) -> Self {
        let nodes = graph.nodes().len().min(MAX_LAYOUT_NODES);
        let columns = nodes.div_ceil(GRID_MAX_ROWS).max(1);
        Self::place_grid(
            graph,
            &Grid {
                columns,
                rows: nodes.div_ceil(columns),
                height: GRID_NODE_H,
                gap: GRID_V_GAP,
            },
        )
    }

    fn centered_kinds(graph: &DagGraph, nodes: usize, center: usize, rect: &Rect) -> Self {
        let neighbors: Vec<_> = (0..nodes).filter(|index| *index != center).collect();
        let (left, right) = neighbors.split_at(neighbors.len().div_ceil(2));
        let mut groups = Vec::with_capacity(3);
        if !left.is_empty() {
            groups.push(left.to_vec());
        }
        groups.push(vec![center]);
        if !right.is_empty() {
            groups.push(right.to_vec());
        }
        let mut layers = vec![0; nodes];
        for (level, group) in groups.iter().enumerate() {
            assign_group_layer(group, level, &mut layers);
        }
        let gap = if rect.size.x < 840.0 { 110.0 } else { 172.0 };
        let mut placed = super::place::place_with_spacing(&groups, nodes, gap, 40.0);
        for node in placed.rects.iter_mut().flatten() {
            node.y = PADDING + (node.y - PADDING) * 1.45;
            node.height = 54.0;
        }
        let height = (placed.height - PADDING * 2.0 - super::NODE_H) * 1.45 + 54.0 + PADDING * 2.0;
        let (edges, dropped_edges) = collect_edges(graph, nodes, &vec![true; graph.edges().len()]);
        Self {
            rects: placed.rects,
            edges,
            order: placed.order,
            columns: placed.columns,
            layers,
            back_edges: 0,
            dropped_nodes: graph.nodes().len().saturating_sub(nodes),
            dropped_edges,
            width: placed.width,
            height,
        }
    }

    fn place_grid(graph: &DagGraph, grid: &Grid) -> Self {
        let node_count = graph.nodes().len().min(MAX_LAYOUT_NODES);
        let dropped_nodes = graph.nodes().len().saturating_sub(node_count);
        if node_count == 0 {
            return Self {
                dropped_nodes,
                ..Self::default()
            };
        }
        let Grid {
            columns,
            rows,
            height,
            gap,
        } = *grid;
        let mut rects = Vec::with_capacity(node_count);
        let mut layers = Vec::with_capacity(node_count);
        let mut grid_columns = Vec::with_capacity(columns);
        for index in 0..node_count {
            let column = index.checked_div(rows).unwrap_or(0);
            let row = index.checked_rem(rows).unwrap_or(0);
            rects.push(Some(LayoutRect {
                x: PADDING + f32_index(column) * (GRID_NODE_W + GRID_H_GAP),
                y: PADDING + f32_index(row) * (height + gap),
                width: GRID_NODE_W,
                height,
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
        let (width, next_height) = grid.size();
        Self {
            rects,
            edges,
            order: (0..node_count).collect(),
            columns: grid_columns,
            layers,
            back_edges: 0,
            dropped_nodes,
            dropped_edges,
            width,
            height: next_height,
        }
    }
}

fn assign_group_layer(group: &[usize], level: usize, layers: &mut [usize]) {
    for &index in group {
        if let Some(layer) = layers.get_mut(index) {
            *layer = level;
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
