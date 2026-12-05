use crate::data::{Graph as DataGraph, Row};
use std::collections::BTreeSet;

use super::graph::{DagGraph, NodeKind, truncate_label};

pub fn from_data_graph(source: &DataGraph) -> DagGraph {
    let mut dag = DagGraph::default();
    let mut rows: Vec<&Row> = source.nodes.iter().collect();
    rows.sort_by(|left, right| {
        (&left.account, &left.region, &left.kind, &left.id).cmp(&(
            &right.account,
            &right.region,
            &right.kind,
            &right.id,
        ))
    });
    for row in rows {
        add_row(&mut dag, row);
    }
    add_resource_edges(&mut dag, source);
    add_tag_affiliations(&mut dag, source);
    dag
}

/// Project a relationship subgraph without inserting account, region, or kind
/// containment nodes. This keeps investigation overlays focused on real
/// resource-to-resource edges.
pub fn from_relationship_graph(source: &DataGraph) -> DagGraph {
    let mut dag = DagGraph::default();
    let mut rows: Vec<&Row> = source.nodes.iter().collect();
    rows.sort_by(|left, right| {
        (&left.account, &left.region, &left.kind, &left.id).cmp(&(
            &right.account,
            &right.region,
            &right.kind,
            &right.id,
        ))
    });
    for row in rows {
        dag.add_node(
            NodeKind::from_facet(&row.kind),
            &row.key,
            resource_card_label(row),
        );
    }
    add_relationship_edges(&mut dag, source);
    add_tag_affiliations(&mut dag, source);
    dag
}

fn resource_card_label(row: &Row) -> String {
    let title = if row.name.trim().is_empty() {
        &row.id
    } else {
        &row.name
    };
    let title = title.replace(['\n', '\r'], " ");
    let kind = row.kind.rsplit("::").next().unwrap_or(&row.kind);
    let kind = kind.replace(['\n', '\r'], " ");
    let chars: Vec<char> = kind.chars().collect();
    let mut subtitle = String::new();
    for (index, ch) in chars.iter().copied().enumerate() {
        let previous = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
        let next = chars.get(index.saturating_add(1)).copied();
        let word_boundary = ch.is_ascii_uppercase()
            && previous.is_some_and(|p| {
                p.is_ascii_lowercase()
                    || p.is_ascii_digit()
                    || (p.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase()))
            });
        if word_boundary && !subtitle.is_empty() {
            subtitle.push(' ');
        }
        subtitle.extend(ch.to_uppercase());
    }
    format!("{title}\n{subtitle}")
}

pub fn relationship_first(source: &DataGraph) -> bool {
    let keys = source
        .nodes
        .iter()
        .map(|row| row.key.as_str())
        .collect::<BTreeSet<_>>();
    source
        .edges
        .iter()
        .any(|edge| keys.contains(edge.from.as_str()) && keys.contains(edge.to.as_str()))
}

fn add_row(dag: &mut DagGraph, row: &Row) {
    let Some((_, _, kind)) = add_containment(dag, row) else {
        return;
    };
    let label = truncate_label(&row.name);
    let Some(resource) = dag.add_node(NodeKind::from_facet(&row.kind), &row.key, label) else {
        return;
    };
    add_containment_edge(dag, kind, resource);
}

fn add_containment(dag: &mut DagGraph, row: &Row) -> Option<(usize, usize, usize)> {
    let account = dag.add_node(
        NodeKind::Account,
        format!("account:{}", row.account),
        row.account.clone(),
    )?;
    let region = dag.add_node(
        NodeKind::Region,
        format!("region:{}/{}", row.account, row.region),
        row.region.clone(),
    )?;
    let kind = dag.add_node(
        NodeKind::Kind,
        format!("kind:{}/{}/{}", row.account, row.region, row.kind),
        row.kind.clone(),
    )?;
    add_containment_edge(dag, account, region);
    add_containment_edge(dag, region, kind);
    Some((account, region, kind))
}

fn add_resource_edges(dag: &mut DagGraph, source: &DataGraph) {
    for edge in &source.edges {
        let from = dag.index_of(&edge.from);
        let to = dag.index_of(&edge.to);
        if let (Some(from), Some(to)) = (from, to) {
            dag.add_overlay_edge(from, to, edge.label.clone(), edge.provenance.clone());
        }
    }
}

fn add_relationship_edges(dag: &mut DagGraph, source: &DataGraph) {
    for edge in &source.edges {
        let from = dag.index_of(&edge.from);
        let to = dag.index_of(&edge.to);
        if let (Some(from), Some(to)) = (from, to) {
            dag.add_relationship_edge(from, to, edge.label.clone(), edge.provenance.clone());
        }
    }
}

fn add_containment_edge(dag: &mut DagGraph, from: usize, to: usize) {
    dag.add_hierarchy_edge(from, to, "contains".to_owned());
}

fn add_tag_affiliations(dag: &mut DagGraph, source: &DataGraph) {
    let Some(root) = source
        .tag_root
        .as_deref()
        .and_then(|key| source.nodes.iter().find(|row| row.key == key))
    else {
        return;
    };
    let Some(resource) = dag.index_of(&root.key) else {
        return;
    };
    source
        .tag_affiliations
        .iter()
        .filter(|entry| entry.tag.account == root.account && entry.tag.region == root.region)
        .for_each(|entry| {
            let tag = &entry.tag;
            let label = truncate_label(&format!("tag: {:?}={:?}", tag.key, tag.value));
            if let Some(node) = dag.add_node(NodeKind::Tag, tag_id(tag), label) {
                dag.add_overlay_edge(resource, node, "has_tag".to_owned(), String::new());
            }
        });
}

fn tag_id(tag: &cmdb_view::ScopedTag) -> String {
    format!(
        "tag:{}:{}:{}:{}:{}:{}:{}:{}",
        tag.account.len(),
        tag.account,
        tag.region.len(),
        tag.region,
        tag.key.len(),
        tag.key,
        tag.value.len(),
        tag.value,
    )
}
