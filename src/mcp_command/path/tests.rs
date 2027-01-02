use super::*;
use crate::mcp_command::render;
use proptest::prelude::*;
use serde_json::json;

fn node(id: &str) -> GraphNode {
    GraphNode {
        account: "123456789012".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::Instance".to_owned(),
        id: id.to_owned(),
    }
}

fn key(id: &str) -> Result<ResourceKey, McpError> {
    Ok(node(id).resource_key()?)
}

fn edge(from: &str, to: &str, relation: &str) -> GraphEdge {
    GraphEdge {
        from: node(from),
        to: node(to),
        relation: relation.to_owned(),
        provenance: "model".to_owned(),
    }
}

fn run_in_memory(
    from: &str,
    to: &str,
    graph: &[GraphEdge],
    max_rows: usize,
    truncate_outgoing: bool,
    truncate_incoming: bool,
) -> Result<(PathSearch, Option<(usize, bool)>), McpError> {
    let mut search = PathSearch::new(key(from)?, key(to)?, max_rows)?;
    let mut first = true;
    while let Some(frontier) = search.take_frontier() {
        let mut expansion = FrontierExpansion::new();
        for batch in frontier.chunks(FRONTIER_BATCH) {
            let nodes = search.batch_nodes(batch)?;
            let outgoing = nodes
                .iter()
                .map(|current| {
                    let rows = graph
                        .iter()
                        .filter(|candidate| &candidate.from == current)
                        .cloned()
                        .collect::<Vec<_>>();
                    (rows, first && truncate_outgoing)
                })
                .collect::<Vec<_>>();
            let incoming = nodes
                .iter()
                .map(|current| {
                    let rows = graph
                        .iter()
                        .filter(|candidate| &candidate.to == current)
                        .cloned()
                        .collect::<Vec<_>>();
                    (rows, truncate_incoming)
                })
                .collect::<Vec<_>>();
            let pages = BatchPages {
                nodes: &nodes,
                outgoing: &outgoing,
                incoming: &incoming,
            };
            for (slot, index) in batch.iter().enumerate() {
                if let Some(found) = search.expand_slot(*index, slot, &pages, &mut expansion)? {
                    let limited = search.is_incomplete() || expansion.incomplete;
                    return Ok((search, Some((found, limited))));
                }
            }
        }
        first = false;
        search.advance_frontier(expansion);
    }
    Ok((search, None))
}

#[test]
fn neighbor_resolves_both_directions_and_ignores_unrelated() {
    let link = edge("i-a", "i-b", "uses");
    assert_eq!(neighbor(&link, &node("i-a")), Some(&node("i-b")));
    assert_eq!(neighbor(&link, &node("i-b")), Some(&node("i-a")));
    assert_eq!(neighbor(&link, &node("i-c")), None);

    let loop_edge = edge("i-a", "i-a", "self");
    assert_eq!(neighbor(&loop_edge, &node("i-a")), Some(&node("i-a")));
}

#[test]
fn path_search_finds_paths_up_to_max_depth_across_edge_directions() -> anyhow::Result<()> {
    let graph = vec![
        edge("n0", "n1", "attached_to"),
        edge("n2", "n1", "routes_to"),
        edge("n2", "n3", "targets"),
    ];
    let (search, found) = run_in_memory("n0", "n3", &graph, 64, false, false)
        .map_err(|error| anyhow::anyhow!(error))?;
    let (found_index, incomplete) =
        found.ok_or_else(|| anyhow::anyhow!("expected 3-hop path to be found"))?;
    anyhow::ensure!(!incomplete);
    let rendered = render::render_path(search.steps(), search.edges(), found_index, incomplete)
        .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(rendered.get("status") == Some(&json!("complete")));
    let node_ids = rendered
        .get("nodes")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("id").and_then(serde_json::Value::as_str))
                .collect::<Vec<_>>()
        });
    anyhow::ensure!(node_ids == Some(vec!["n0", "n1", "n2", "n3"]));
    let edge_count = rendered
        .get("path")
        .and_then(serde_json::Value::as_array)
        .map(Vec::len);
    anyhow::ensure!(edge_count == Some(3));
    Ok(())
}

#[test]
fn path_search_stops_at_max_depth_and_marks_incomplete() -> anyhow::Result<()> {
    let graph = vec![
        edge("n0", "n1", "r"),
        edge("n1", "n2", "r"),
        edge("n2", "n3", "r"),
        edge("n3", "n4", "r"),
    ];
    let (search, found) = run_in_memory("n0", "n4", &graph, 64, false, false)
        .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(found.is_none());
    anyhow::ensure!(search.exhausted_status() == "incomplete");
    Ok(())
}

#[test]
fn path_search_reports_not_found_for_complete_disconnected_graph() -> anyhow::Result<()> {
    let graph = vec![
        edge("n0", "n1", "r"),
        edge("n1", "n0", "r"),
        edge("n0", "n0", "loop"),
        edge("n2", "n3", "r"),
    ];
    let (search, found) = run_in_memory("n0", "n3", &graph, 64, false, false)
        .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(found.is_none());
    anyhow::ensure!(search.exhausted_status() == "not_found");
    anyhow::ensure!(search.steps().len() == 2);
    Ok(())
}

#[test]
fn path_search_enforces_max_rows_budget() -> anyhow::Result<()> {
    let graph = vec![
        edge("n0", "n1", "r"),
        edge("n0", "n2", "r"),
        edge("n0", "n3", "r"),
    ];
    let (search, found) = run_in_memory("n0", "n3", &graph, 1, false, false)
        .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(found.is_none());
    anyhow::ensure!(search.exhausted_status() == "incomplete");
    anyhow::ensure!(search.steps().len() <= 2);
    anyhow::ensure!(search.edges().len() <= 1);
    Ok(())
}

#[test]
fn earlier_truncation_survives_a_later_match() -> anyhow::Result<()> {
    let graph = [edge("n0", "n1", "r"), edge("n1", "n2", "r")];
    let (_, found) = run_in_memory("n0", "n2", &graph, 64, true, false)?;
    assert!(matches!(found, Some((_, true))));
    Ok(())
}

#[test]
fn path_search_propagates_truncated_frontier_pages() -> anyhow::Result<()> {
    let graph = vec![edge("n0", "n1", "r")];
    let (search, found) = run_in_memory("n0", "n1", &graph, 64, true, false)
        .map_err(|error| anyhow::anyhow!(error))?;
    let (index, incomplete) = found.ok_or_else(|| anyhow::anyhow!("expected target"))?;
    anyhow::ensure!(incomplete);
    let rendered = render::render_path(search.steps(), search.edges(), index, incomplete)
        .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(rendered.get("status") == Some(&json!("path_found_incomplete_frontier")));

    let (exhausted, not_found) = run_in_memory("n0", "n9", &graph, 64, false, true)
        .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(not_found.is_none());
    anyhow::ensure!(exhausted.exhausted_status() == "incomplete");
    Ok(())
}

#[test]
fn path_search_reports_missing_step_or_page_errors() -> anyhow::Result<()> {
    let mut search = PathSearch::new(
        key("n0").map_err(|e| anyhow::anyhow!(e))?,
        key("n1").map_err(|e| anyhow::anyhow!(e))?,
        8,
    )
    .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(
        search.batch_nodes(&[99]).unwrap_err().to_string() == "path frontier step is missing"
    );
    anyhow::ensure!(search.step_key(99).unwrap_err().to_string() == "path result node is missing");

    let nodes = vec![node("n0")];
    let empty_pages = vec![(Vec::new(), false)];
    let mut expansion = FrontierExpansion::new();

    let missing_step = BatchPages {
        nodes: &nodes,
        outgoing: &empty_pages,
        incoming: &empty_pages,
    };
    anyhow::ensure!(
        search
            .expand_slot(99, 0, &missing_step, &mut expansion)
            .unwrap_err()
            .to_string()
            == "path step is missing"
    );

    let missing_out = BatchPages {
        nodes: &nodes,
        outgoing: &[],
        incoming: &empty_pages,
    };
    anyhow::ensure!(
        search
            .expand_slot(0, 0, &missing_out, &mut expansion)
            .unwrap_err()
            .to_string()
            == "outgoing path page is missing"
    );

    let missing_in = BatchPages {
        nodes: &nodes,
        outgoing: &empty_pages,
        incoming: &[],
    };
    anyhow::ensure!(
        search
            .expand_slot(0, 0, &missing_in, &mut expansion)
            .unwrap_err()
            .to_string()
            == "incoming path page is missing"
    );

    let missing_node = BatchPages {
        nodes: &[],
        outgoing: &empty_pages,
        incoming: &empty_pages,
    };
    anyhow::ensure!(
        search
            .expand_slot(0, 0, &missing_node, &mut expansion)
            .unwrap_err()
            .to_string()
            == "path batch node is missing"
    );
    Ok(())
}

proptest! {
    #[test]
    fn bfs_maintains_bounds_uniqueness_and_edge_validity(
        raw_edges in proptest::collection::vec((0usize..8, 0usize..8), 0..20),
        target_id in 1usize..8,
        max_rows in 1usize..=16,
    ) {
        let graph = raw_edges
            .into_iter()
            .enumerate()
            .map(|(idx, (from, to))| {
                edge(
                    &format!("n{from}"),
                    &format!("n{to}"),
                    &format!("rel-{idx}"),
                )
            })
            .collect::<Vec<_>>();
        let target_name = format!("n{target_id}");
        let result = run_in_memory("n0", &target_name, &graph, max_rows, false, false);
        prop_assert!(result.is_ok());
        if let Ok((search, found)) = result {
            prop_assert!(search.steps().len() <= max_rows.saturating_add(1));
            prop_assert!(search.edges().len() <= max_rows);

            let mut unique_keys = BTreeSet::new();
            for step in search.steps() {
                prop_assert!(step.depth <= MAX_PATH_DEPTH);
                prop_assert!(unique_keys.insert(step.key.clone()));
            }

            if let Some((mut current, _)) = found {
                let mut hops = 0usize;
                let target_key = key(&target_name);
                prop_assert_eq!(search.step_key(current).ok(), target_key.ok());
                loop {
                    let step = search.steps().get(current);
                    prop_assert!(step.is_some());
                    if let Some(present_step) = step {
                        match present_step.parent {
                            Some((parent_index, edge_index)) => {
                                let parent = search.steps().get(parent_index);
                                let link = search.edges().get(edge_index);
                                prop_assert!(parent.is_some());
                                prop_assert!(link.is_some());
                                if let (Some(present_parent), Some(present_link)) = (parent, link) {
                                    let parent_node = GraphNode::from(&present_parent.key);
                                    let child_node = GraphNode::from(&present_step.key);
                                    prop_assert_eq!(
                                        neighbor(present_link, &parent_node),
                                        Some(&child_node)
                                    );
                                }
                                hops = hops.saturating_add(1);
                                prop_assert!(hops <= MAX_PATH_DEPTH);
                                current = parent_index;
                            }
                            None => {
                                prop_assert_eq!(current, 0);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}
