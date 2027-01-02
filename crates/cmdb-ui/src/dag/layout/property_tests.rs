use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};

use super::{
    DagLayout, H_GAP, LayoutRect, MAX_LAYERS, MAX_LAYOUT_NODES, NODE_H, NODE_W, PADDING, V_GAP,
    WRAP_ROWS,
};
use crate::dag::graph::{DagGraph, NodeKind};

fn config() -> Config {
    Config {
        cases: 128,
        max_shrink_iters: 1000,
        rng_seed: RngSeed::Fixed(0x4C41_594F_5554_5453),
        ..Config::default()
    }
}

fn build_graph(node_count: usize, edges: Vec<(usize, usize)>) -> DagGraph {
    let mut graph = DagGraph::default();
    for index in 0..node_count {
        let kind = match index % 3 {
            0 => NodeKind::Ec2,
            1 => NodeKind::S3,
            _ => NodeKind::Lambda,
        };
        graph.add_node(kind, format!("n{index}"), format!("node {index}"));
    }
    for (from, to) in edges {
        if from < node_count && to < node_count {
            let _ = graph.add_edge(from, to);
        }
    }
    graph
}

#[derive(Debug, Clone)]
struct GraphSpec {
    node_count: usize,
    edges: Vec<(usize, usize)>,
}

fn graph_strategy(max_nodes: usize, max_edges: usize) -> impl Strategy<Value = GraphSpec> {
    (0..=max_nodes).prop_flat_map(move |node_count| {
        let edge_limit = max_edges.min(node_count.saturating_mul(2));
        let edge_pairs = (0..node_count)
            .prop_flat_map(move |from| (0..node_count).prop_map(move |to| (from, to)));
        prop::collection::vec(edge_pairs, 0..=edge_limit)
            .prop_map(move |edges| GraphSpec { node_count, edges })
    })
}

fn dag_strategy(max_nodes: usize, max_edges: usize) -> impl Strategy<Value = GraphSpec> {
    (2..=max_nodes).prop_flat_map(move |node_count| {
        let edge_limit = max_edges.min(node_count.saturating_mul(2));
        let edge_pairs = (0..node_count).prop_flat_map(move |from| {
            (1..node_count).prop_map(move |offset| {
                let to = (from + offset) % node_count;
                if from < to { (from, to) } else { (to, from) }
            })
        });
        prop::collection::vec(edge_pairs, 0..=edge_limit)
            .prop_map(move |edges| GraphSpec { node_count, edges })
    })
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn node_accounting_is_consistent(spec in graph_strategy(300, 600)) {
        let graph = build_graph(spec.node_count, spec.edges);
        let layout = DagLayout::compute(&graph);

        let node_count_actual = graph.nodes().len().min(MAX_LAYOUT_NODES);

        prop_assert_eq!(layout.node_count(), node_count_actual);
        let mut order = layout.order().to_vec();
        order.sort_unstable();
        prop_assert!(order.into_iter().eq(0..node_count_actual));

        for index in 0..node_count_actual {
            prop_assert!(layout.rect(index).is_some(),
                "node {} not dropped but has no rect", index);
        }

        let expected_dropped = graph.nodes().len().saturating_sub(MAX_LAYOUT_NODES);
        prop_assert_eq!(layout.dropped_nodes(), expected_dropped,
            "dropped nodes mismatch: got {}, expected {}",
            layout.dropped_nodes(), expected_dropped);

        for index in node_count_actual..graph.nodes().len() {
            prop_assert!(layout.rect(index).is_none(),
                "dropped node {} has a rect", index);
        }
    }

    #[test]
    fn placed_rects_do_not_overlap(spec in graph_strategy(200, 400)) {
        let graph = build_graph(spec.node_count, spec.edges);
        let layout = DagLayout::compute(&graph);

        let placed: Vec<(usize, LayoutRect)> = (0..graph.nodes().len().min(MAX_LAYOUT_NODES))
            .filter_map(|i| layout.rect(i).map(|r| (i, r)))
            .collect();

        for (k, (i, ra)) in placed.iter().enumerate() {
            for (_, (j, rb)) in placed.iter().enumerate().skip(k.saturating_add(1)) {
                let overlap = ra.x < rb.x + rb.width && rb.x < ra.x + ra.width
                    && ra.y < rb.y + rb.height && rb.y < ra.y + ra.height;
                prop_assert!(!overlap,
                    "rects {}/{} overlap: {:?} vs {:?}", i, j, ra, rb);
            }
        }
    }

    #[test]
    fn rects_fit_within_layout_bounds(spec in graph_strategy(200, 400)) {
        let graph = build_graph(spec.node_count, spec.edges);
        let layout = DagLayout::compute(&graph);

        let node_count_actual = graph.nodes().len().min(MAX_LAYOUT_NODES);
        let mut max_right = 0.0_f32;

        for index in 0..node_count_actual {
            if let Some(rect) = layout.rect(index) {
                prop_assert!(rect.x >= super::PADDING,
                    "node {}: rect.x {} less than PADDING", index, rect.x);
                prop_assert!(rect.y >= super::PADDING,
                    "node {}: rect.y {} less than PADDING", index, rect.y);
                prop_assert!(rect.width > 0.0,
                    "node {}: rect.width not positive", index);
                prop_assert!(rect.height > 0.0,
                    "node {}: rect.height not positive", index);
                prop_assert!(rect.x + rect.width <= layout.width() + 0.001,
                    "node {}: rect extends past width", index);
                prop_assert!(rect.y + rect.height <= layout.height() + 0.001,
                    "node {}: rect extends past height", index);
                if rect.right() > max_right {
                    max_right = rect.right();
                }
            }
        }

        prop_assert!(
            if node_count_actual == 0 {
                layout.width() == 0.0
                    && layout.height() == 0.0
                    && layout.order().is_empty()
                    && layout.edges().is_empty()
                    && layout.back_edges() == 0
                    && layout.dropped_nodes() == 0
                    && layout.dropped_edges() == 0
            } else {
                layout.width() >= max_right + super::PADDING - 0.001
                    && layout.width() <= max_right + super::PADDING + 0.001
            },
            "empty layout outputs or width mismatch: width {}, height {}, max_right {} + PADDING",
            layout.width(), layout.height(), max_right
        );
    }

    #[test]
    fn compute_is_deterministic(spec in graph_strategy(100, 200)) {
        let graph = build_graph(spec.node_count, spec.edges);

        let layout1 = DagLayout::compute(&graph);
        let layout2 = DagLayout::compute(&graph);

        prop_assert_eq!(layout1, layout2, "compute is not deterministic");
    }

    #[test]
    fn viewport_and_pick_match_full_scan(
        spec in graph_strategy(200, 400),
        x in -200.0f32..1800.0,
        y in -100.0f32..1800.0,
        width in 0.0f32..1600.0,
        height in 0.0f32..1200.0,
    ) {
        let layout = DagLayout::compute(&build_graph(spec.node_count, spec.edges));
        let bounds = LayoutRect { x, y, width, height };
        let expected: Vec<_> = layout.order().iter().copied().filter(|&node| {
            layout.rect(node).is_some_and(|rect| rect.intersects(bounds))
        }).collect();
        let visible: Vec<_> = layout.visible_columns(bounds)
            .flat_map(|column| layout.visible_rows(column, bounds))
            .filter_map(|slot| layout.order().get(slot).copied())
            .collect();
        prop_assert_eq!(visible, expected);
        let picked = layout.order().iter().rev().copied().find(|&node| {
            layout.rect(node).is_some_and(|rect| rect.contains(x, y))
        });
        prop_assert_eq!(layout.hit_test(x, y), picked);
    }

    #[test]
    fn edge_consistency_holds(spec in graph_strategy(100, 200)) {
        let graph = build_graph(spec.node_count, spec.edges);
        let layout = DagLayout::compute(&graph);

        let node_count_actual = graph.nodes().len().min(MAX_LAYOUT_NODES);
        let mut back_count = 0_usize;

        for edge in layout.edges() {
            prop_assert!(edge.from < node_count_actual,
                "edge.from {} out of range", edge.from);
            prop_assert!(edge.to < node_count_actual,
                "edge.to {} out of range", edge.to);

            if edge.from == edge.to {
                prop_assert!(edge.back, "self-loop is not marked back");
            }

            if let (Some(from_layer), Some(to_layer)) =
                (layout.layer(edge.from), layout.layer(edge.to))
            {
                if edge.back {
                    prop_assert!(from_layer >= to_layer,
                        "back edge from {} (layer {}) to {} (layer {})",
                        edge.from, from_layer, edge.to, to_layer);
                } else {
                    let clamped = to_layer == MAX_LAYERS.saturating_sub(1);
                    prop_assert!(from_layer < to_layer || clamped,
                        "forward edge from {} (layer {}) to {} (layer {})",
                        edge.from, from_layer, edge.to, to_layer);
                }
            }

            if edge.back {
                back_count = back_count.saturating_add(1);
            }
        }

        prop_assert_eq!(layout.back_edges(), back_count,
            "back_edges() mismatch: layout says {}, counted {}",
            layout.back_edges(), back_count);
        prop_assert!(layout.back_edges() <= layout.edges().len(),
            "back edge count exceeds edge count");
    }

    #[test]
    fn layer_indices_are_bounded(spec in graph_strategy(100, 200)) {
        let graph = build_graph(spec.node_count, spec.edges);
        let layout = DagLayout::compute(&graph);

        for index in 0..graph.nodes().len().min(MAX_LAYOUT_NODES) {
            if let Some(layer) = layout.layer(index) {
                prop_assert!(layer < MAX_LAYERS,
                    "node {} at layer {}, exceeds MAX_LAYERS={}",
                    index, layer, MAX_LAYERS);
            }
        }
    }

    #[test]
    fn dag_only_graphs_have_no_back_edges(spec in dag_strategy(100, 200)) {
        let graph = build_graph(spec.node_count, spec.edges);
        let layout = DagLayout::compute(&graph);
        prop_assert_eq!(layout.back_edges(), 0,
            "DAG graph should have no back edges, got {}", layout.back_edges());
    }

    #[test]
    fn edge_count_matches_graph_edges(spec in graph_strategy(100, 200)) {
        let graph = build_graph(spec.node_count, spec.edges);
        let layout = DagLayout::compute(&graph);

        let node_count_actual = graph.nodes().len().min(MAX_LAYOUT_NODES);
        let dropped = graph.edges().iter().filter(|e| {
            e.from >= node_count_actual || e.to >= node_count_actual
        }).count();

        prop_assert_eq!(layout.edges().len().saturating_add(layout.dropped_edges()),
            graph.edges().len(),
            "edge count mismatch: layout {} + dropped {} != graph {}",
            layout.edges().len(), layout.dropped_edges(), graph.edges().len());
        prop_assert_eq!(layout.dropped_edges(), dropped,
            "dropped_edges() mismatch: layout {} vs computed {}",
            layout.dropped_edges(), dropped);
    }
}

#[test]
fn empty_graph_layout_is_valid() {
    let graph = DagGraph::default();
    let layout = DagLayout::compute(&graph);

    assert_eq!(layout.node_count(), 0);
    assert_eq!(layout.dropped_nodes(), 0);
    assert_eq!(layout.dropped_edges(), 0);
    assert_eq!(layout.edges().len(), 0);
    assert_eq!(layout.back_edges(), 0);
    assert!(layout.order().is_empty());
    assert_eq!(layout.width(), 0.0);
    assert_eq!(layout.height(), 0.0);
    assert!(layout.rect(0).is_none());
    assert_eq!(layout.hit_test(0.0, 0.0), None);
    let bounds = LayoutRect {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };
    assert_eq!(layout.visible_columns(bounds), 0..0);
    assert!(
        layout
            .visible_columns(bounds)
            .flat_map(|column| layout.visible_rows(column, bounds))
            .next()
            .is_none()
    );
}

#[test]
fn graph_at_node_cap_places_every_node() {
    let edges: Vec<(usize, usize)> = (0..99).map(|i| (i, i + 1)).collect();
    let graph = build_graph(MAX_LAYOUT_NODES, edges);
    let layout = DagLayout::compute(&graph);

    assert_eq!(graph.nodes().len(), MAX_LAYOUT_NODES);
    assert_eq!(layout.dropped_nodes(), 0);
    for index in 0..MAX_LAYOUT_NODES {
        assert!(layout.rect(index).is_some(), "node {} has no rect", index);
    }
}

#[test]
fn viewport_and_pick_include_card_boundaries_but_not_gutters() -> Result<(), &'static str> {
    let layout = DagLayout::compute(&build_graph(3, vec![(0, 1), (0, 2)]));
    let card = layout.rect(1).ok_or("missing first child")?;
    let next = layout.rect(2).ok_or("missing second child")?;
    let bottom = card.y + card.height;

    assert_eq!(layout.hit_test(card.right(), bottom), Some(1));
    assert_eq!(layout.hit_test(card.right().next_up(), bottom), None);
    assert_eq!(layout.hit_test(card.right(), bottom.next_up()), None);

    let bounds = LayoutRect {
        x: card.right(),
        y: bottom,
        width: 0.0,
        height: next.y - bottom,
    };
    let visible: Vec<_> = layout
        .visible_columns(bounds)
        .flat_map(|column| layout.visible_rows(column, bounds))
        .filter_map(|slot| layout.order().get(slot).copied())
        .collect();
    assert_eq!(visible, vec![1, 2]);
    Ok(())
}

fn fan_out(children: usize, sink: bool) -> Result<DagGraph, &'static str> {
    let mut graph = DagGraph::default();
    let hub = graph.add_node(NodeKind::Ec2, "hub", "hub").ok_or("hub")?;
    let mut child_nodes = Vec::with_capacity(children);
    for index in 0..children {
        let child = graph
            .add_node(NodeKind::S3, format!("c{index}"), format!("child {index}"))
            .ok_or("child")?;
        graph.add_edge(hub, child);
        child_nodes.push(child);
    }
    if sink {
        let sink_node = graph
            .add_node(NodeKind::Lambda, "sink", "sink")
            .ok_or("sink")?;
        for child in child_nodes {
            graph.add_edge(child, sink_node);
        }
    }
    Ok(graph)
}

fn assert_no_overlap(layout: &DagLayout, count: usize) -> Result<(), Box<dyn std::error::Error>> {
    let placed: Vec<(usize, LayoutRect)> = (0..count)
        .filter_map(|index| layout.rect(index).map(|rect| (index, rect)))
        .collect();
    for (k, (i, a)) in placed.iter().enumerate() {
        assert_no_overlap_with_later_rects(&placed, k, *i, *a)?;
    }
    Ok(())
}

fn assert_no_overlap_with_later_rects(
    placed: &[(usize, LayoutRect)],
    k: usize,
    i: usize,
    a: LayoutRect,
) -> Result<(), Box<dyn std::error::Error>> {
    for (j, b) in placed.iter().skip(k.saturating_add(1)) {
        let overlap =
            a.x < b.right() && b.x < a.right() && a.y < b.y + b.height && b.y < a.y + a.height;
        if overlap {
            return Err(format!("rects {i}/{j} overlap: {a:?} vs {b:?}").into());
        }
    }
    Ok(())
}

#[test]
fn given_a_layer_of_fourteen_when_placed_then_positions_match_the_unwrapped_layout()
-> Result<(), Box<dyn std::error::Error>> {
    let layout = DagLayout::compute(&fan_out(14, false)?);
    let expected_x = PADDING + NODE_W + H_GAP;
    let mut ys = Vec::new();
    for child in 1..=14 {
        let rect = layout.rect(child).ok_or("child rect")?;
        assert_eq!(rect.x, expected_x, "child {child} left the single column");
        ys.push(rect.y);
    }
    ys.sort_by(f32::total_cmp);
    let expected_ys: Vec<f32> = (0..14_u16)
        .map(|row| PADDING + f32::from(row) * (NODE_H + V_GAP))
        .collect();
    assert_eq!(ys, expected_ys);
    Ok(())
}

#[test]
fn given_a_layer_of_two_hundred_when_placed_then_no_column_is_taller_than_fourteen_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let layout = DagLayout::compute(&fan_out(200, false)?);
    let mut xs = Vec::new();
    for child in 1..=200 {
        let rect = layout.rect(child).ok_or("child rect")?;
        xs.push(rect.x);
    }
    for &x in &xs {
        let rows = xs.iter().filter(|&&other| other == x).count();
        assert!(rows <= WRAP_ROWS, "column at x {x} holds {rows} rows");
    }
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    assert_eq!(xs.len(), 200_usize.div_ceil(WRAP_ROWS));
    let tallest = 2.0 * PADDING + f32::from(14_u16) * (NODE_H + V_GAP) - V_GAP;
    assert!(
        layout.height() <= tallest + 0.001,
        "height {} too tall",
        layout.height()
    );
    Ok(())
}

#[test]
fn given_a_wrapped_layer_when_placed_then_no_two_nodes_overlap_and_the_next_layer_starts_to_its_right()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = fan_out(200, true)?;
    let layout = DagLayout::compute(&graph);
    assert_no_overlap(&layout, graph.nodes().len())?;
    let sink = layout.rect(201).ok_or("sink rect")?;
    let mut wrapped_right = f32::MIN;
    for child in 1..=200 {
        let rect = layout.rect(child).ok_or("child rect")?;
        wrapped_right = wrapped_right.max(rect.right());
    }
    assert!(
        sink.x > wrapped_right,
        "sink {} starts inside the wrapped layer",
        sink.x
    );
    Ok(())
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn wrapped_layers_never_overlap_on_random_dags(
        spec in dag_strategy(120, 240),
        fan in 0_usize..=200,
    ) {
        let mut graph = build_graph(spec.node_count, spec.edges);
        for index in 0..fan {
            if let Some(child) = graph.add_node(
                NodeKind::S3,
                format!("fan{index}"),
                format!("fan {index}"),
            ) {
                let _ = graph.add_edge(0, child);
            }
        }
        let layout = DagLayout::compute(&graph);
        let result = assert_no_overlap(&layout, graph.nodes().len().min(MAX_LAYOUT_NODES));
        prop_assert!(result.is_ok(), "{:?}", result);
    }
}
