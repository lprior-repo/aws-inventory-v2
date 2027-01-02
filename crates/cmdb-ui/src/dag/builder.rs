use crate::age::{now_ms, recently_changed};
use crate::data::{Edge, Graph as DataGraph, Row};
use crate::naming::short_name;
use std::collections::BTreeSet;

use super::graph::{DagGraph, NodeKind, truncate_label};

#[must_use]
pub fn from_data_graph(source: &DataGraph) -> DagGraph {
    let mut dag = project(source.nodes.iter().collect(), source.edges.iter(), false);
    add_tag_affiliations(&mut dag, source);
    dag
}

#[must_use]
pub fn from_relationship_graph(source: &DataGraph) -> DagGraph {
    let mut dag = project(source.nodes.iter().collect(), source.edges.iter(), true);
    add_tag_affiliations(&mut dag, source);
    dag
}

#[must_use]
pub fn from_filtered(view: crate::data::FilteredGraph<'_>) -> (DagGraph, bool) {
    let relationships = has_relationship(view.nodes.iter().copied(), view.edges.iter().copied());
    (
        project(view.nodes, view.edges.into_iter(), relationships),
        relationships,
    )
}

#[must_use]
pub fn from_filtered_relationships(view: crate::data::FilteredGraph<'_>) -> DagGraph {
    project(view.nodes, view.edges.into_iter(), true)
}

fn project<'a>(
    mut rows: Vec<&Row>,
    edges: impl Iterator<Item = &'a Edge>,
    relationships: bool,
) -> DagGraph {
    let mut dag = DagGraph::default();
    let now = now_ms();
    rows.sort_by(|left, right| {
        (&left.account, &left.region, &left.kind, &left.id).cmp(&(
            &right.account,
            &right.region,
            &right.kind,
            &right.id,
        ))
    });
    for row in rows {
        let recent = recently_changed(now, row.last_changed_ms);
        add_projected_row(&mut dag, row, recent, relationships);
    }
    for edge in edges {
        add_projected_edge(&mut dag, edge, relationships);
    }
    dag
}

fn add_projected_row(dag: &mut DagGraph, row: &Row, recent: bool, relationships: bool) {
    if relationships {
        let node = dag.add_node(
            NodeKind::from_facet(&row.kind),
            &row.key,
            resource_card_label(row),
        );
        mark_recent(dag, node, recent);
        return;
    }
    add_row(dag, row, recent);
}

fn add_projected_edge(dag: &mut DagGraph, edge: &Edge, relationships: bool) {
    let (Some(from), Some(to)) = (dag.index_of(&edge.from), dag.index_of(&edge.to)) else {
        return;
    };
    if relationships {
        dag.add_relationship_edge(from, to, edge.label.clone(), edge.provenance.clone());
        return;
    }
    dag.add_overlay_edge(from, to, edge.label.clone(), edge.provenance.clone());
}

fn resource_card_label(row: &Row) -> String {
    let title = short_name(&row.name, &row.id).replace(['\n', '\r'], " ");
    if row.key.starts_with(crate::explore::canvas::STACK_PREFIX) {
        return format!("{title}\n");
    }
    format!("{title}\n{}", kind_label(&row.kind))
}

#[must_use]
pub fn kind_label(kind: &str) -> String {
    let inner_kind = kind.rsplit_once("::").map_or(kind, |(_, inner)| inner);
    let inner_kind_2 = inner_kind.replace(['\n', '\r'], " ");
    let chars: Vec<char> = inner_kind_2.chars().collect();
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
    subtitle
}

#[must_use]
pub fn relationship_first(source: &DataGraph) -> bool {
    has_relationship(source.nodes.iter(), source.edges.iter())
}

fn has_relationship<'a>(
    rows: impl Iterator<Item = &'a Row>,
    mut edges: impl Iterator<Item = &'a Edge>,
) -> bool {
    let keys = rows.map(|row| row.key.as_str()).collect::<BTreeSet<_>>();
    edges.any(|edge| keys.contains(edge.from.as_str()) && keys.contains(edge.to.as_str()))
}

fn add_row(dag: &mut DagGraph, row: &Row, recent: bool) {
    let Some((_, _, kind)) = add_containment(dag, row) else {
        return;
    };
    let title = short_name(&row.name, &row.id).replace(['\n', '\r'], " ");
    let label = truncate_label(&title);
    let Some(resource) = dag.add_node(NodeKind::from_facet(&row.kind), &row.key, label) else {
        return;
    };
    mark_recent(dag, Some(resource), recent);
    add_containment_edge(dag, kind, resource);
}

fn mark_recent(dag: &mut DagGraph, node: Option<usize>, recent: bool) {
    if let Some(present_node) = node.filter(|_| recent) {
        dag.mark_recently_changed(present_node);
    }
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
