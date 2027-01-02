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
        for (node, (edges, &layer)) in out.iter().zip(layer_of).enumerate() {
            let next = layer.saturating_add(1);
            for &(target, _) in edges {
                add_layer_link(&mut adj, layer_of, node, target, next);
            }
        }
        adj
    }
}

pub(super) fn outgoing(graph: &DagGraph, node_count: usize) -> Vec<Vec<(usize, usize)>> {
    let mut out = vec![Vec::new(); node_count];
    for (edge_index, edge) in graph.edges().iter().enumerate() {
        if edge.layout
            && edge.to < node_count
            && let Some(list) = out.get_mut(edge.from)
        {
            list.push((edge.to, edge_index));
        }
    }
    out.iter_mut().for_each(|edges| edges.sort_unstable());
    out
}

fn add_layer_link(
    adj: &mut Adjacency,
    layer_of: &[usize],
    node: usize,
    target: usize,
    next: usize,
) {
    if layer_of.get(target) != Some(&next) {
        return;
    }
    let Some(succs) = adj.succs.get_mut(node) else {
        return;
    };
    if succs.last() == Some(&target) {
        return;
    }
    let Some(preds) = adj.preds.get_mut(target) else {
        return;
    };
    succs.push(target);
    preds.push(node);
}
