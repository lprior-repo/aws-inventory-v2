use super::DagView;
use crate::dag::graph::DagGraph;
use crate::dag::layout::LayoutRect;
use makepad_widgets::DVec2;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Lane {
    start: f64,
    end: f64,
}

fn offset(index: usize, total: usize) -> f64 {
    let intervals = total.saturating_sub(1);
    let Some(width) = u32::try_from(intervals).ok().filter(|count| *count > 0) else {
        return 0.0;
    };
    let at = u32::try_from(index).unwrap_or_default().min(width);
    38.0 * (f64::from(at) / f64::from(width) - 0.5)
}

pub(super) fn plan(graph: &DagGraph) -> Vec<Lane> {
    let Some(center) = graph.kind_center() else {
        return Vec::new();
    };
    let left = graph.nodes().len().saturating_sub(1).div_ceil(2);
    let mut sides = [BTreeMap::<usize, Vec<usize>>::new(), BTreeMap::new()];
    for (index, edge) in graph.edges().iter().enumerate() {
        if edge.from == edge.to || (edge.from != center && edge.to != center) {
            continue;
        }
        let other = if edge.from == center {
            edge.to
        } else {
            edge.from
        };
        let position = other.saturating_sub(usize::from(other > center));
        if let Some(side) = sides.get_mut(usize::from(position >= left)) {
            side.entry(other).or_default().push(index);
        }
    }
    let mut lanes = vec![Lane::default(); graph.edges().len()];
    for side in sides {
        fill_side(&mut lanes, graph, center, side);
    }
    lanes
}

fn fill_side(
    lanes: &mut [Lane],
    graph: &DagGraph,
    center: usize,
    side: BTreeMap<usize, Vec<usize>>,
) {
    let total = side.values().map(Vec::len).sum();
    let mut start = 0usize;
    for group in side.into_values() {
        for (position, &slot) in group.iter().enumerate() {
            let inner = offset(start.saturating_add(position), total);
            let outer = offset(position, group.len());
            assign_lane(lanes, graph, center, slot, (inner, outer));
        }
        start = start.saturating_add(group.len());
    }
}

fn assign_lane(
    lanes: &mut [Lane],
    graph: &DagGraph,
    center: usize,
    slot: usize,
    (inner, outer): (f64, f64),
) {
    let Some((lane, edge)) = lanes.get_mut(slot).zip(graph.edges().get(slot)) else {
        return;
    };
    let (start, end) = if edge.from == center {
        (inner, outer)
    } else {
        (outer, inner)
    };
    *lane = Lane { start, end };
}

impl DagView {
    pub(super) fn routed_anchors(
        &self,
        source: usize,
        from: LayoutRect,
        to: LayoutRect,
    ) -> (DVec2, DVec2, bool, f64) {
        let (mut start, mut end, forward, bend) = self.edge_anchors(from, to);
        if let Some(lane) = self.lanes.get(source) {
            let scale = f64::from(self.view.scale);
            start.y += lane.start * scale;
            end.y += lane.end * scale;
        }
        (start, end, forward, bend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dag::graph::NodeKind;

    #[test]
    fn centered_parallel_and_reverse_links_have_distinct_ports() -> Result<(), &'static str> {
        let mut graph = DagGraph::default();
        for key in ["policy", "role", "function"] {
            graph.add_node(NodeKind::Other, key, key);
        }
        graph.set_grid_layout(true);
        graph.center_kind("role");
        for (from, to, name) in [
            (0, 1, "Attached"),
            (0, 1, "Boundary"),
            (1, 0, "Trust"),
            (2, 1, "Assumes"),
        ] {
            assert!(graph.add_relationship_edge(from, to, name.into(), String::new()));
        }
        let result = plan(&graph);
        let [first, second, reverse, single] = result.as_slice() else {
            return Err("missing lane");
        };
        assert!(first.start < second.start && second.start < reverse.end);
        assert!(first.end < second.end && second.end < reverse.start);
        assert_eq!(single, &Lane::default());
        Ok(())
    }

    #[test]
    fn ports_stay_inside_the_card_and_are_symmetric() {
        for n in 1..=64usize {
            for i in 0..n {
                let y = offset(i, n);
                assert!(y.abs() <= 19.0);
                assert!((y + offset(n.saturating_sub(i).saturating_sub(1), n)).abs() < 1e-10);
            }
        }
    }
}
