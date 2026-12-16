use super::builder;
use super::graph::{DagGraph, MAX_EDGES, MAX_LABEL_CHARS, MAX_NODES, NodeKind, truncate_label};
use super::layout::DagLayout;

#[cfg(test)]
#[path = "projection_tests.rs"]
mod projection_tests;

#[test]
fn labels_are_capped() {
    let long = "a".repeat(MAX_LABEL_CHARS.saturating_add(8));
    let capped = truncate_label(&long);
    assert_eq!(capped.chars().count(), MAX_LABEL_CHARS);
    assert!(capped.ends_with('…'));
    assert_eq!(truncate_label("short"), "short");
}

#[test]
fn duplicate_nodes_and_edges_collapse() {
    let mut graph = DagGraph::default();
    assert!(graph.is_empty());
    let first = graph.add_node(NodeKind::Ec2, "id", "label");
    let second = graph.add_node(NodeKind::S3, "id", "other");
    assert_eq!(first, second);
    assert!(!graph.is_empty());
    assert_eq!(graph.len(), 1);
    assert!(graph.add_edge(0, 0));
    assert_eq!(graph.edges().len(), 1);
    assert!(!graph.add_edge(0, 0));
    assert_eq!(graph.edges().len(), 1);
    let mut graph = chain();
    assert!(!graph.add_edge(0, 1));
    assert_eq!(graph.edges().len(), 2);
}

#[test]
fn node_cap_truncates_explicitly() {
    let mut graph = DagGraph::default();
    for index in 0..MAX_NODES + 5 {
        graph.add_node(NodeKind::Other, format!("cap{index}"), "cap");
    }
    assert_eq!(graph.len(), MAX_NODES);
    assert_eq!(graph.dropped_nodes(), 5);
}

#[test]
fn edge_cap_drops_exact_overflow_and_layout_stays_acyclic() {
    let mut graph = DagGraph::default();
    for index in 0..100 {
        graph.add_node(NodeKind::Other, format!("e{index}"), "e");
    }
    for from in 0..100 {
        for to in from + 1..100 {
            graph.add_overlay_edge(from, to, "rel".to_owned(), String::new());
        }
    }
    assert_eq!(graph.edges().len(), MAX_EDGES);
    assert_eq!(graph.dropped_edges(), 4950 - MAX_EDGES);
    let layout = DagLayout::compute(&graph);
    assert_eq!(layout.edges().len(), MAX_EDGES);
    assert_eq!(layout.dropped_edges(), 0);
    assert_eq!(layout.back_edges(), 0);
}

fn chain() -> DagGraph {
    let mut graph = DagGraph::default();
    for index in 0..3 {
        graph.add_node(NodeKind::Ec2, format!("n{index}"), format!("node {index}"));
    }
    graph.add_edge(0, 1);
    graph.add_edge(1, 2);
    graph
}

fn projected_row(account: &str, region: &str, kind: &str, id: &str, key: &str) -> crate::data::Row {
    crate::data::Row {
        account: account.to_owned(),
        region: region.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
        name: id.to_owned(),
        key: key.to_owned(),
        record_bytes: Some(1),
        content_hash: Some(String::new()),
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    }
}

#[test]
fn live_neighbor_projection_uses_full_resource_keys_and_hierarchy() {
    let mut data = crate::data::Data::default();
    let source_row = projected_row(
        "111111111111",
        "us-east-1",
        "AWS::EC2::VPC",
        "vpc-a",
        "key-vpc",
    );
    let target_row = projected_row(
        "111111111111",
        "us-east-1",
        "AWS::EC2::Subnet",
        "subnet-a",
        "key-subnet",
    );
    data.replace_page(vec![source_row.clone(), target_row.clone()], 2, false);
    data.set_graph(
        crate::data::Graph {
            nodes: vec![source_row, target_row],
            edges: vec![crate::data::Edge {
                from: "key-vpc".to_owned(),
                to: "key-subnet".to_owned(),
                label: "CONTAINS".to_owned(),
                provenance: "collector".to_owned(),
            }],
            truncated: false,
            ..crate::data::Graph::default()
        },
        None,
    );
    let graph = builder::from_data_graph(&data.visual_graph());
    assert_eq!(graph.len(), 6);
    assert_eq!(graph.edges().len(), 6);
}

#[test]
fn relationship_projection_omits_synthetic_taxonomy_and_keeps_named_arrows() {
    let source = crate::data::Graph {
        nodes: vec![
            projected_row(
                "111111111111",
                "us-east-1",
                "AWS::EC2::VPC",
                "vpc-a",
                "key-vpc",
            ),
            projected_row(
                "111111111111",
                "us-east-1",
                "AWS::EC2::Subnet",
                "subnet-a",
                "key-subnet",
            ),
        ],
        edges: vec![crate::data::Edge {
            from: "key-vpc".to_owned(),
            to: "key-subnet".to_owned(),
            label: "CONTAINS".to_owned(),
            provenance: "AWS API".to_owned(),
        }],
        ..crate::data::Graph::default()
    };
    assert!(builder::relationship_first(&source));
    let graph = builder::from_relationship_graph(&source);
    assert_eq!(graph.nodes().len(), 2);
    assert_eq!(graph.edges().len(), 1);
    let vpc = graph.index_of("key-vpc").expect("vpc node");
    let subnet = graph.index_of("key-subnet").expect("subnet node");
    assert!(
        graph
            .node(vpc)
            .is_some_and(|node| node.label().starts_with("vpc-a\n"))
    );
    assert_eq!(graph.edges()[0].relation, "CONTAINS");
    assert_eq!(graph.edges()[0].provenance, "AWS API");
    let labels = super::relations::relation_labels(&graph, &[true, true]);
    assert_eq!(labels.len(), 1);
    assert_eq!(labels[0].text, "CONTAINS · AWS API");
    let layout = DagLayout::compute_relationship(&graph);
    assert!(layout.layer(vpc) < layout.layer(subnet));
}

#[test]
fn relationship_projection_lays_out_three_hops_and_breaks_cycles() {
    let ids = ["resource-a", "resource-b", "resource-c", "resource-d"];
    let edges = [
        ("resource-a", "resource-b"),
        ("resource-b", "resource-c"),
        ("resource-c", "resource-d"),
        ("resource-d", "resource-b"),
    ];
    let source = crate::data::Graph {
        nodes: ids
            .iter()
            .map(|id| projected_row("111111111111", "us-east-1", "AWS::EC2::Instance", id, id))
            .collect(),
        edges: edges
            .iter()
            .map(|(from, to)| crate::data::Edge {
                from: (*from).to_owned(),
                to: (*to).to_owned(),
                label: "depends_on".to_owned(),
                provenance: "fixture".to_owned(),
            })
            .collect(),
        ..crate::data::Graph::default()
    };
    let graph = builder::from_relationship_graph(&source);
    let layout = DagLayout::compute_relationship(&graph);
    let x = |id| {
        let index = graph.index_of(id).expect("resource node");
        layout.rect(index).expect("laid out node").x
    };
    assert!(x("resource-a") < x("resource-b"));
    assert!(x("resource-b") < x("resource-c"));
    assert!(x("resource-c") < x("resource-d"));
    // Column pitch is node width plus the relationship gap (250px), so hops stay apart.
    assert!(x("resource-b") - x("resource-a") > 240.0);
    assert_eq!(layout.back_edges(), 1);
}

#[test]
fn relationship_layout_keeps_tag_affiliations_beside_resource_edges() {
    let mut source = crate::data::Graph {
        nodes: vec![projected_row(
            "111111111111",
            "us-east-1",
            "AWS::EC2::VPC",
            "vpc-a",
            "key-vpc",
        )],
        ..crate::data::Graph::default()
    };
    assert!(!builder::relationship_first(&source));
    source.edges.push(crate::data::Edge {
        from: "key-vpc".to_owned(),
        to: "key-vpc".to_owned(),
        label: "references".to_owned(),
        provenance: String::new(),
    });
    source.tag_affiliations.push(cmdb_view::TagAffiliation {
        tag: cmdb_view::ScopedTag {
            account: "111111111111".to_owned(),
            region: "us-east-1".to_owned(),
            key: "env".to_owned(),
            value: "test".to_owned(),
        },
        provenance: "test".to_owned(),
    });
    assert!(builder::relationship_first(&source));
}
