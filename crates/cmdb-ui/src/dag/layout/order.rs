use super::adjacency::Adjacency;
use super::{MAX_LAYERS, ORDER_PASSES, f32_index};

pub(super) struct CycleBreak {
    pub(super) kept: Vec<bool>,
    pub(super) back: usize,
    finished: Vec<usize>,
}

#[derive(Clone, Copy)]
enum Visit {
    New,
    OnPath,
    Done,
}

pub(super) fn break_cycles(out: &[Vec<(usize, usize)>], edge_count: usize) -> CycleBreak {
    let mut states = vec![Visit::New; out.len()];
    let mut stack = Vec::new();
    let mut broken = CycleBreak {
        kept: vec![true; edge_count],
        back: 0,
        finished: Vec::with_capacity(out.len()),
    };
    for start in 0..out.len() {
        begin_branch(start, out, &mut states, &mut stack, &mut broken);
    }
    broken
}

fn begin_branch(
    start: usize,
    out: &[Vec<(usize, usize)>],
    states: &mut [Visit],
    stack: &mut Vec<(usize, usize)>,
    broken: &mut CycleBreak,
) {
    let Some(visit @ Visit::New) = states.get_mut(start) else {
        return;
    };
    *visit = Visit::OnPath;
    stack.push((start, 0));
    finish_branch(out, states, stack, broken);
}

fn finish_branch(
    out: &[Vec<(usize, usize)>],
    states: &mut [Visit],
    stack: &mut Vec<(usize, usize)>,
    broken: &mut CycleBreak,
) {
    while let Some((node, next)) = stack.last_mut() {
        let node = *node;
        let Some(&(target, edge)) = out.get(node).and_then(|edges| edges.get(*next)) else {
            finish_node(node, states, broken);
            stack.pop();
            continue;
        };
        *next = next.saturating_add(1);
        visit_target(target, edge, states, stack, broken);
    }
}

fn finish_node(node: usize, states: &mut [Visit], broken: &mut CycleBreak) {
    if let Some(visit) = states.get_mut(node) {
        *visit = Visit::Done;
    }
    broken.finished.push(node);
}

fn visit_target(
    target: usize,
    edge: usize,
    states: &mut [Visit],
    stack: &mut Vec<(usize, usize)>,
    broken: &mut CycleBreak,
) {
    match states.get_mut(target) {
        Some(visit @ Visit::New) => {
            *visit = Visit::OnPath;
            stack.push((target, 0));
        }
        Some(Visit::OnPath) => break_back_edge(edge, broken),
        _ => {}
    }
}

fn break_back_edge(edge: usize, broken: &mut CycleBreak) {
    if let Some(flag) = broken.kept.get_mut(edge) {
        *flag = false;
    }
    broken.back = broken.back.saturating_add(1);
}

pub(super) fn assign_layers(out: &[Vec<(usize, usize)>], broken: &CycleBreak) -> Vec<usize> {
    let mut layers = vec![0_usize; out.len()];
    for &node in broken.finished.iter().rev() {
        assign_layer_from(node, out, broken, &mut layers);
    }
    layers
}

fn assign_layer_from(
    node: usize,
    out: &[Vec<(usize, usize)>],
    broken: &CycleBreak,
    layers: &mut [usize],
) {
    let Some((&layer, edges)) = layers.get(node).zip(out.get(node)) else {
        return;
    };
    let next = layer.saturating_add(1).min(MAX_LAYERS.saturating_sub(1));
    for &(target, edge) in edges {
        if broken.kept.get(edge) == Some(&true)
            && let Some(slot) = layers.get_mut(target)
        {
            *slot = (*slot).max(next);
        }
    }
}

pub(super) fn order_layers(
    node_count: usize,
    layer_of: &[usize],
    adj: &Adjacency,
) -> Vec<Vec<usize>> {
    let mut layers = group_layers(layer_of);
    let mut positions = vec![0.0; node_count];
    layers
        .iter()
        .for_each(|layer| update_positions(layer, &mut positions));
    let mut keyed = Vec::new();
    for _ in 0..ORDER_PASSES {
        let down = sweep_down(&mut layers, &mut positions, &mut keyed, adj);
        let up = sweep_up(&mut layers, &mut positions, &mut keyed, adj);
        if !down && !up {
            break;
        }
    }
    layers
}

fn group_layers(layer_of: &[usize]) -> Vec<Vec<usize>> {
    let mut layer_count = 0;
    for &layer in layer_of {
        layer_count = layer_count.max(layer.saturating_add(1));
    }
    let mut layers = vec![Vec::new(); layer_count.max(1)];
    for (node, &layer) in layer_of.iter().enumerate() {
        if let Some(list) = layers.get_mut(layer) {
            list.push(node);
        }
    }
    layers
}

fn sweep_down(
    layers: &mut [Vec<usize>],
    positions: &mut [f32],
    keyed: &mut Vec<(u32, usize)>,
    adj: &Adjacency,
) -> bool {
    let mut changed = false;
    layers.iter_mut().skip(1).for_each(|layer| {
        changed |= sort_layer(layer, &adj.preds, positions, keyed);
    });
    changed
}

fn sweep_up(
    layers: &mut [Vec<usize>],
    positions: &mut [f32],
    keyed: &mut Vec<(u32, usize)>,
    adj: &Adjacency,
) -> bool {
    let last = layers.len().saturating_sub(1);
    let mut changed = false;
    layers.iter_mut().take(last).rev().for_each(|layer| {
        changed |= sort_layer(layer, &adj.succs, positions, keyed);
    });
    changed
}

fn update_positions(layer: &[usize], positions: &mut [f32]) {
    layer.iter().enumerate().for_each(|(position, &node)| {
        if let Some(slot) = positions.get_mut(node) {
            *slot = f32_index(position);
        }
    });
}

fn sort_layer(
    layer: &mut [usize],
    neighbors: &[Vec<usize>],
    positions: &mut [f32],
    keyed: &mut Vec<(u32, usize)>,
) -> bool {
    if layer.len() <= 1 {
        return false;
    }
    keyed.clear();
    keyed.extend(
        layer
            .iter()
            .map(|&node| (barycenter(node, neighbors, positions).to_bits(), node)),
    );
    if keyed.is_sorted() {
        return false;
    }
    keyed.sort_unstable();
    layer
        .iter_mut()
        .zip(keyed.iter())
        .for_each(|(slot, &(_, node))| {
            *slot = node;
        });
    update_positions(layer, positions);
    true
}

fn barycenter(node: usize, neighbors: &[Vec<usize>], positions: &[f32]) -> f32 {
    let Some(present_neighbors) = neighbors.get(node).filter(|nodes| !nodes.is_empty()) else {
        return positions.get(node).map_or(0.0, |&position| position);
    };
    let sum: f32 = present_neighbors
        .iter()
        .filter_map(|&neighbor| positions.get(neighbor).copied())
        .sum();
    sum / f32_index(present_neighbors.len())
}
