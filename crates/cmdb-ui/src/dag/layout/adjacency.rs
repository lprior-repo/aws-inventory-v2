use crate::dag::graph::DagGraph;

pub(super) struct Adjacency {
    pub(super) preds: Vec<Vec<usize>>,
    pub(super) succs: Vec<Vec<usize>>,
}

impl Adjacency {
    pub(super) fn between_layers(out: &[Vec<(usize, usize)>], layer_of: &[usize]) -> Self {
        let mut adj = Self {
            preds: vec![Vec::new(); out.len()],
            succs: vec![Vec::new(); out.len()],
        };
        // Keep one neighbor per pair for ordering; the drawn edges are unchanged.
        for (node, (edges, &layer)) in out.iter().zip(layer_of).enumerate() {
            let next = layer.saturating_add(1);
            for &(target, _) in edges {
                if layer_of.get(target) == Some(&next)
                    && let Some(succs) = adj.succs.get_mut(node)
                    && succs.last() != Some(&target)
                    && let Some(preds) = adj.preds.get_mut(target)
                {
                    succs.push(target);
                    preds.push(node);
                }
            }
        }
        adj
    }
}

pub(super) fn outgoing(graph: &DagGraph, node_count: usize) -> Vec<Vec<(usize, usize)>> {
    let mut out = vec![Vec::new(); node_count];
    for (edge_index, edge) in graph.edges().iter().enumerate() {
        if !edge.overlay
            && edge.to < node_count
            && let Some(list) = out.get_mut(edge.from)
        {
            list.push((edge.to, edge_index));
        }
    }
    out.iter_mut().for_each(|edges| edges.sort_unstable());
    out
}
