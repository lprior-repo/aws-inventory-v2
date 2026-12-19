use crate::data::{Edge, Graph, Row};
use inventory_core::inventory::ResourceKey;
#[cfg(test)]
use inventory_read::model::StoredResource;
use inventory_read::model::{GraphEdge, GraphNode, ResourceRow};

#[cfg(test)]
pub(super) fn row_from_resource(resource: &StoredResource) -> Result<Row, String> {
    let key = &resource.key;
    let hash = hex_digest(resource.content_hash.as_bytes())?;
    Ok(Row {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: key.id.as_str().to_owned(),
        name: resource
            .name
            .clone()
            .unwrap_or_else(|| key.id.as_str().to_owned()),
        key: resource_key_text(key)?,
        record_bytes: Some(resource.record.as_bytes().len()),
        content_hash: Some(hash),
        first_seen_ms: Some(resource.first_seen_ms),
        last_changed_ms: Some(resource.last_changed_ms),
        tags: resource.tags.clone(),
        tags_truncated: resource.tags_truncated,
        tag_observation: resource.tag_observation.clone(),
    })
}

pub(super) fn row_from_row(row: ResourceRow) -> Result<Row, String> {
    let ResourceRow {
        key,
        name,
        record_bytes,
        content_hash,
        first_seen_ms,
        last_changed_ms,
        tags,
        tags_truncated,
        tag_observation,
    } = row;
    let key_text = resource_key_text(&key)?;
    let hash = hex_digest(content_hash.as_bytes())?;
    let id = key.id.as_str().to_owned();
    Ok(Row {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: id.clone(),
        name: name.unwrap_or_else(|| id.clone()),
        key: key_text,
        record_bytes: Some(record_bytes),
        content_hash: Some(hash),
        first_seen_ms: Some(first_seen_ms),
        last_changed_ms: Some(last_changed_ms),
        tags,
        tags_truncated,
        tag_observation,
    })
}

pub(crate) fn apply_resource_row(node: &mut Row, row: ResourceRow) -> Result<(), String> {
    let hash = hex_digest(row.content_hash.as_bytes())?;
    if let Some(name) = row.name {
        node.name = name;
    } else if node.name != node.id {
        node.name.clone_from(&node.id);
    }
    node.record_bytes = Some(row.record_bytes);
    node.content_hash = Some(hash);
    node.first_seen_ms = Some(row.first_seen_ms);
    node.last_changed_ms = Some(row.last_changed_ms);
    node.tags = row.tags;
    node.tags_truncated = row.tags_truncated;
    node.tag_observation = row.tag_observation;
    Ok(())
}

pub(crate) fn graph_from_edges(root: &GraphNode, edges: Vec<GraphEdge>) -> Result<Graph, String> {
    let key = graph_node_key(root)?;
    let mut graph = Graph {
        tag_root: Some(key.clone()),
        ..Graph::default()
    };
    let mut seen_nodes =
        std::collections::HashSet::with_capacity(edges.len().saturating_mul(2).saturating_add(1));
    insert_graph_node(&mut graph, &mut seen_nodes, root, key);
    for edge in edges {
        let from = graph_node_key(&edge.from)?;
        let to = graph_node_key(&edge.to)?;
        insert_graph_node(&mut graph, &mut seen_nodes, &edge.from, from.clone());
        insert_graph_node(&mut graph, &mut seen_nodes, &edge.to, to.clone());
        graph.edges.push(Edge {
            from,
            to,
            label: edge.relation,
            provenance: edge.provenance,
        });
    }
    Ok(graph)
}

fn insert_graph_node(
    graph: &mut Graph,
    seen_nodes: &mut std::collections::HashSet<String>,
    node: &GraphNode,
    key: String,
) {
    if !seen_nodes.insert(key.clone()) {
        return;
    }
    graph.nodes.push(Row {
        account: node.account.clone(),
        region: node.region.clone(),
        kind: node.kind.clone(),
        id: node.id.clone(),
        name: node.id.clone(),
        key,
        record_bytes: None,
        content_hash: None,
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    });
}

pub(super) fn graph_node_key(node: &GraphNode) -> Result<String, String> {
    let key = node.resource_key().map_err(|error| error.to_string())?;
    resource_key_text(&key)
}

fn resource_key_text(key: &ResourceKey) -> Result<String, String> {
    hex_digest(key.digest().as_bytes())
}

fn hex_digest(bytes: &[u8]) -> Result<String, String> {
    let mut digest = String::with_capacity(bytes.len().saturating_mul(2));
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for &byte in bytes {
        for nibble in [byte >> 4, byte & 0x0f] {
            let digit = HEX.get(usize::from(nibble)).ok_or("Invalid hex digit")?;
            digest.push(char::from(*digit));
        }
    }
    Ok(digest)
}

#[cfg(test)]
#[path = "projection/tests.rs"]
mod tests;
