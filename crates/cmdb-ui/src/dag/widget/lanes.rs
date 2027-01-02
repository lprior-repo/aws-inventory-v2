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
    let width = match u32::try_from(intervals) {
        Ok(count) if count > 0 => count,
        _ => return 0.0,
    };
    let at = match u32::try_from(index) {
        Ok(value) => value.min(width),
        Err(_) => 0,
    };
    38.0 * (f64::from(at) / f64::from(width) - 0.5)
}

pub(super) fn plan(graph: &DagGraph) -> Vec<Lane> {
    let Some(center) = graph.kind_center() else {
        return Vec::new();
    };
    let left = graph.nodes().len().saturating_sub(1).div_ceil(2);
    let mut sides = [BTreeMap::<usize, Vec<usize>>::new(), BTreeMap::new()];
    for (index, edge) in graph.edges().iter().enumerate() {
        collect_edge(&mut sides, center, left, index, edge);
    }
    let mut lanes = vec![Lane::default(); graph.edges().len()];
    for side in sides {
        fill_side(&mut lanes, graph, center, side);
    }
    lanes
}

fn collect_edge(
    sides: &mut [BTreeMap<usize, Vec<usize>>; 2],
    center: usize,
    left: usize,
    index: usize,
    edge: &crate::dag::graph::DagEdge,
) {
    if edge.from == edge.to || (edge.from != center && edge.to != center) {
        return;
    }
    let other = if edge.from == center {
        edge.to
    } else {
        edge.from
    };
    let position = other.saturating_sub(usize::from(other > center));
    let side_index = usize::from(position >= left);
    let Some(side) = sides.get_mut(side_index) else {
        return;
    };
    side.entry(other).or_default().push(index);
}

struct SideFill<'a> {
    lanes: &'a mut [Lane],
    graph: &'a DagGraph,
    center: usize,
    total: usize,
    start: usize,
}

impl SideFill<'_> {
    fn group(&mut self, group: &[usize]) {
        for (position, &slot) in group.iter().enumerate() {
            self.slot(slot, position, group.len());
        }
        self.start = self.start.saturating_add(group.len());
    }

    fn slot(&mut self, slot: usize, position: usize, group_len: usize) {
        let Some((lane, edge)) = self.lanes.get_mut(slot).zip(self.graph.edges().get(slot)) else {
            return;
        };
        let inner = offset(self.start.saturating_add(position), self.total);
        let outer = offset(position, group_len);
        *lane = if edge.from == self.center {
            Lane {
                start: inner,
                end: outer,
            }
        } else {
            Lane {
                start: outer,
                end: inner,
            }
        };
    }
}

fn fill_side(
    lanes: &mut [Lane],
    graph: &DagGraph,
    center: usize,
    side: BTreeMap<usize, Vec<usize>>,
) {
    let total = side.values().map(Vec::len).sum();
    let mut fill = SideFill {
        lanes,
        graph,
        center,
        total,
        start: 0,
    };
    for group in side.into_values() {
        fill.group(&group);
    }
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
