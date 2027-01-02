use super::*;

type BoxError = Box<dyn std::error::Error>;

fn node(id: &str) -> GraphNode {
    GraphNode {
        account: "111111111111".into(),
        region: "us-east-1".into(),
        kind: "AWS::EC2::VPC".into(),
        id: id.into(),
    }
}

#[test]
fn isolated_graph_root_is_preserved_without_fabricated_sql_metadata() -> Result<(), BoxError> {
    let root = node("isolated");
    let graph = graph_from_edges(&root, Vec::new())?;
    let key = graph_node_key(&root)?;
    assert_eq!(graph.tag_root.as_deref(), Some(key.as_str()));
    assert_eq!(
        graph.nodes,
        vec![Row {
            account: root.account,
            region: root.region,
            kind: root.kind,
            id: root.id.clone(),
            name: root.id,
            key,
            record_bytes: None,
            content_hash: None,
            first_seen_ms: None,
            last_changed_ms: None,
            tags: Vec::new(),
            tags_truncated: false,
            tag_observation: None,
        }]
    );
    assert!(graph.edges.is_empty());
    Ok(())
}

#[test]
fn connected_graph_root_is_first_and_unique_for_incoming_and_self_edges() -> Result<(), BoxError> {
    let root = node("root");
    let neighbor = node("neighbor");
    let edges: Vec<_> = [neighbor.clone(), root.clone()]
        .into_iter()
        .map(|from| GraphEdge {
            from,
            to: root.clone(),
            relation: "related".into(),
            provenance: "model".into(),
        })
        .collect();
    let graph = graph_from_edges(&root, edges)?;
    let root_key = graph_node_key(&root)?;
    let neighbor_key = graph_node_key(&neighbor)?;
    assert_eq!(graph.tag_root.as_deref(), Some(root_key.as_str()));
    assert_eq!(
        graph.nodes.iter().map(|row| &row.key).collect::<Vec<_>>(),
        vec![&root_key, &neighbor_key]
    );
    assert_eq!(
        graph.edges,
        vec![
            Edge {
                from: neighbor_key,
                to: root_key.clone(),
                label: "related".into(),
                provenance: "model".into(),
            },
            Edge {
                from: root_key.clone(),
                to: root_key,
                label: "related".into(),
                provenance: "model".into(),
            },
        ]
    );
    Ok(())
}

#[test]
fn consuming_graph_edges_keeps_first_seen_node_order_and_edge_metadata() -> Result<(), BoxError> {
    let root = node("root");
    let first = node("first");
    let second = node("second");
    let edge = |from: GraphNode, to: GraphNode, relation: &str| GraphEdge {
        from,
        to,
        relation: relation.to_owned(),
        provenance: "stored".to_owned(),
    };
    let graph = graph_from_edges(
        &root,
        vec![
            edge(root.clone(), first.clone(), "owns"),
            edge(first.clone(), second.clone(), "uses"),
            edge(root.clone(), first.clone(), "owns"),
        ],
    )?;
    let keys: Vec<_> = [root, first, second]
        .iter()
        .map(graph_node_key)
        .collect::<Result<_, _>>()?;
    assert_eq!(
        graph.nodes.iter().map(|row| &row.key).collect::<Vec<_>>(),
        keys.iter().collect::<Vec<_>>()
    );
    assert_eq!(graph.edges.len(), 3);
    assert_eq!(graph.edges[0].label, "owns");
    assert_eq!(graph.edges[1].label, "uses");
    assert_eq!(graph.edges[2].label, "owns");
    assert!(
        graph
            .edges
            .iter()
            .all(|item_edge| item_edge.provenance == "stored")
    );
    Ok(())
}

#[test]
fn digest_hex_is_lowercase_and_keeps_leading_zeroes() {
    assert_eq!(
        hex_digest(&[0x00, 0x01, 0x0a, 0x10, 0xff]).unwrap_or_default(),
        "00010a10ff"
    );
}
