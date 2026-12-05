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
        tag_observation: resource.tag_observation,
    })
}

pub(super) fn row_from_row(row: &ResourceRow) -> Result<Row, String> {
    let key = &row.key;
    let hash = hex_digest(row.content_hash.as_bytes())?;
    Ok(Row {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: key.id.as_str().to_owned(),
        name: row
            .name
            .clone()
            .unwrap_or_else(|| key.id.as_str().to_owned()),
        key: resource_key_text(key)?,
        record_bytes: Some(row.record_bytes),
        content_hash: Some(hash),
        first_seen_ms: Some(row.first_seen_ms),
        last_changed_ms: Some(row.last_changed_ms),
        tags: row.tags.clone(),
        tags_truncated: row.tags_truncated,
        tag_observation: row.tag_observation,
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
    // An isolated root has no edge endpoints, but still needs SQL enrichment.
    // Keeping it first also includes it in the bounded enrichment pass.
    insert_graph_node(&mut graph, root, key);
    edges.iter().try_fold(graph, |mut graph, edge| {
        let from = graph_node_key(&edge.from)?;
        let to = graph_node_key(&edge.to)?;
        insert_graph_node(&mut graph, &edge.from, from.clone());
        insert_graph_node(&mut graph, &edge.to, to.clone());
        graph.edges.push(Edge {
            from,
            to,
            label: edge.relation.clone(),
            provenance: edge.provenance.clone(),
        });
        Ok(graph)
    })
}

fn insert_graph_node(graph: &mut Graph, node: &GraphNode, key: String) {
    if !graph.nodes.iter().any(|row| row.key == key) {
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
    bytes.iter().try_for_each(|byte| {
        std::fmt::Write::write_fmt(&mut digest, format_args!("{byte:02x}"))
            .map_err(|_| "failed to encode inventory hash".to_owned())
    })?;
    Ok(digest)
}

#[cfg(test)]
#[path = "projection/tests.rs"]
mod tests;
