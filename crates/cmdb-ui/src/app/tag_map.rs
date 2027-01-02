use crate::dag::estate::layout::MAX_ESTATE_NODES;
use crate::data::{Edge, Estate, Row};
#[cfg(test)]
use inventory_relationships::tags::HUB_PREFIX as HUB;
use inventory_relationships::tags::{self, Coverage, Limits, Node};

const MAX_EDGES: usize = 20_000;

#[derive(Default)]
pub(super) struct Cache {
    source: std::sync::Weak<Vec<Row>>,
    query: String,
    graph: Estate,
    fingerprint: u64,
    key_source: std::sync::Weak<Vec<Row>>,
    key_key: String,
    key_graph: Estate,
    key_source_fingerprint: u64,
    key_fingerprint: u64,
    group_source: std::sync::Weak<Vec<Row>>,
    group_key: String,
    group_value: String,
    group_graph: Estate,
    group_source_fingerprint: u64,
    group_fingerprint: u64,
    counts_source: std::sync::Weak<Vec<Row>>,
    counts_key: String,
    counts_fingerprint: u64,
    counts_untagged: usize,
    counts_unknown: usize,
    counts_grouping_key: Option<String>,
    shown_counts_source: std::sync::Weak<Vec<Row>>,
    shown_counts_key: String,
    shown_counts_fingerprint: u64,
    shown_counts_untagged: usize,
    shown_counts_unknown: usize,
}

fn tagged_fingerprint(estate: &Estate) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    crate::dag::estate::model::fingerprint(estate).hash(&mut hasher);
    for row in estate.nodes.iter() {
        row.tags.len().hash(&mut hasher);
        for tag in &row.tags {
            tag.key.hash(&mut hasher);
            tag.value.hash(&mut hasher);
        }
    }
    hasher.finish()
}

pub struct KeyScoped<'a> {
    row: &'a Row,
    pairs: Vec<inventory_relationships::tags::TagPair<'a>>,
}

impl<'a> KeyScoped<'a> {
    fn new(key: &'a str, row: &'a Row) -> Self {
        Self {
            row,
            pairs: row
                .tags
                .iter()
                .filter(move |tag| tag.key == key)
                .map(|tag| inventory_relationships::tags::TagPair {
                    key: &tag.key,
                    value: &tag.value,
                })
                .collect(),
        }
    }
}

impl<'a> inventory_relationships::tags::TaggedResource for KeyScoped<'a> {
    fn resource_key(&self) -> &str {
        &self.row.key
    }

    fn coverage(&self) -> Coverage {
        self.row.coverage()
    }

    fn tags(&self) -> impl Iterator<Item = inventory_relationships::tags::TagPair<'_>> {
        self.pairs.iter().map(|pair| inventory_relationships::tags::TagPair {
            key: pair.key,
            value: pair.value,
        })
    }
}

pub fn key_ranking(estate: &Estate) -> Vec<(String, usize)> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for row in estate.nodes.iter() {
        for tag in &row.tags {
            let count = counts.entry(tag.key.clone()).or_default();
            *count = count.saturating_add(1);
        }
    }
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked
}

pub fn pick_grouping_key(estate: &Estate) -> Option<String> {
    key_ranking(estate).into_iter().next().map(|(key, _)| key)
}

pub fn has_key_count(estate: &Estate, key: &str) -> usize {
    estate.nodes.iter().filter(|row| row.tags.iter().any(|tag| tag.key == key)).count()
}

pub fn unknown_count(estate: &Estate, key: &str) -> usize {
    estate.nodes.iter().filter(|row| (row.tag_observation.is_none() || row.tag_observation.as_ref().is_some_and(|observation| observation.coverage != inventory_core::inventory::TagCoverage::Complete)) && !row.tags.iter().any(|tag| tag.key == key)).count()
}

pub fn select_group(estate: &Estate, key: &str, value: &str) -> Estate {
    let nodes: Vec<Row> = estate.nodes.iter().filter(|row| row.tags.iter().any(|tag| tag.key == key && tag.value == value)).cloned().collect();
    let keys: std::collections::HashSet<&str> = nodes.iter().map(|row| row.key.as_str()).collect();
    let edges = estate.edges.iter().filter(|edge| keys.contains(edge.from.as_str()) && keys.contains(edge.to.as_str())).cloned().collect();
    Estate { nodes: nodes.into(), edges, ..Estate::default() }
}

pub fn resource_shown_count(estate: &Estate) -> usize {
    estate.nodes.iter().filter(|row| !row.key.starts_with(inventory_relationships::tags::HUB_PREFIX)).count()
}

pub fn tag_scope_label(key: &str, shown: usize, untagged: usize, unknown: usize) -> String {
    let mut parts = vec![format!("Showing {shown}.")];
    if untagged > 0 {
        parts.push(format!("{untagged} have no \"{key}\" tag."));
    }
    if unknown > 0 {
        parts.push(format!("{unknown} have unknown tags."));
    }
    parts.join(" ")
}

pub fn tag_group_from_hub(id: &str) -> Option<String> {
    let pair = inventory_relationships::tags::TagPair::from_hub_id(id)?;
    Some(format!("{}={}", pair.key, pair.value))
}

pub fn group_member_count(estate: &Estate) -> usize {
    estate.nodes.len()
}

pub fn grouping_counts(estate: &Estate, key: &str) -> (Vec<(String, usize)>, usize, usize) {
    let mut by_value: std::collections::BTreeMap<String, std::collections::HashSet<&str>> = std::collections::BTreeMap::new();
    for row in estate.nodes.iter() {
        for tag in row.tags.iter().filter(|tag| tag.key == key) {
            by_value.entry(tag.value.clone()).or_default().insert(row.key.as_str());
        }
    }
    let counts = by_value.into_iter().map(|(value, rows)| (value, rows.len())).collect();
    (counts, untagged_count(estate, key), unknown_count(estate, key))
}

pub fn untagged_count(estate: &Estate, key: &str) -> usize {
    estate
        .nodes
        .iter()
        .filter(|row| row.tag_observation.as_ref().is_some_and(|observation| observation.coverage == inventory_core::inventory::TagCoverage::Complete) && !row.tags.iter().any(|tag| tag.key == key))
        .count()
}

fn project_key_scoped(estate: &Estate, key: &str) -> Estate {
    let wrapped: Vec<KeyScoped<'_>> = estate.nodes.iter().map(|row| KeyScoped::new(key, row)).collect();
    let graph = inventory_relationships::tags::project(
        &wrapped,
        "",
        inventory_relationships::tags::Limits {
            nodes: MAX_ESTATE_NODES,
            memberships: MAX_EDGES,
        },
    );
    let nodes = graph
        .nodes
        .into_iter()
        .map(|node| match node {
            inventory_relationships::tags::Node::Resource(wrapped) => Row {
                key: wrapped.row.key.clone(),
                kind: wrapped.row.kind.clone(),
                account: wrapped.row.account.clone(),
                region: wrapped.row.region.clone(),
                id: wrapped.row.id.clone(),
                name: wrapped.row.name.clone(),
                last_changed_ms: wrapped.row.last_changed_ms,
                ..Row::default()
            },
            inventory_relationships::tags::Node::Hub(tag) => {
                let label = tag.label();
                Row {
                    key: tag.hub_id(),
                    kind: "AWS::Tags::SharedTag".into(),
                    id: label.clone(),
                    name: label,
                    ..Row::default()
                }
            }
        })
        .collect::<Vec<_>>();
    let edges = graph
        .memberships
        .into_iter()
        .map(|membership| Edge {
            from: membership.resource.row.key.clone(),
            to: membership.tag.hub_id(),
            label: "HAS_TAG".into(),
            provenance: "resource-tags".into(),
        })
        .collect();
    Estate {
        nodes: nodes.into(),
        edges,
        edges_truncated: graph.coverage == Coverage::Partial,
        ..Estate::default()
    }
}

impl Cache {
    pub(super) fn get(&mut self, estate: &Estate, query: &str) -> (&Estate, u64) {
        let source = std::sync::Arc::downgrade(&estate.nodes);
        let trimmed_query = query.trim();
        if !self.source.ptr_eq(&source) || self.query != trimmed_query {
            self.source = source;
            self.query.clear();
            self.query.push_str(trimmed_query);
            self.graph = project(estate, trimmed_query);
            self.fingerprint = crate::dag::estate::model::fingerprint(&self.graph);
        }
        (&self.graph, self.fingerprint)
    }
}

impl Cache {
    pub(super) fn get_group(&mut self, estate: &Estate, key: &str, value: &str) -> (&Estate, u64) {
        let source = std::sync::Arc::downgrade(&estate.nodes);
        let source_fingerprint = crate::dag::estate::model::fingerprint(estate);
        if !self.group_source.ptr_eq(&source) || self.group_key != key || self.group_value != value || self.group_source_fingerprint != source_fingerprint {
            self.group_source = source;
            self.group_key.clear();
            self.group_key.push_str(key);
            self.group_value.clear();
            self.group_value.push_str(value);
            self.group_graph = select_group(estate, key, value);
            self.group_source_fingerprint = source_fingerprint;
            self.group_fingerprint = tagged_fingerprint(&self.group_graph);
        }
        (&self.group_graph, self.group_fingerprint)
    }

    pub(super) fn counts_for_shown(&mut self, estate: &Estate, key: &str) -> (usize, usize) {
        let source = std::sync::Arc::downgrade(&estate.nodes);
        if !self.shown_counts_source.ptr_eq(&source) || self.shown_counts_key != key || self.shown_counts_fingerprint != crate::dag::estate::model::fingerprint(estate) {
            self.shown_counts_source = source;
            self.shown_counts_key.clear();
            self.shown_counts_key.push_str(key);
            self.shown_counts_fingerprint = crate::dag::estate::model::fingerprint(estate);
            self.shown_counts_untagged = untagged_count(estate, key);
            self.shown_counts_unknown = unknown_count(estate, key);
        }
        (self.shown_counts_untagged, self.shown_counts_unknown)
    }

    pub(super) fn counts_for(
        &mut self,
        estate: &Estate,
        key: &str,
    ) -> (usize, usize, Option<String>) {
        let source = std::sync::Arc::downgrade(&estate.nodes);
        let fingerprint = crate::dag::estate::model::fingerprint(estate);
        if !self.counts_source.ptr_eq(&source)
            || self.counts_key != key
            || self.counts_fingerprint != fingerprint
        {
            self.counts_source = source;
            self.counts_key.clear();
            self.counts_key.push_str(key);
            self.counts_fingerprint = fingerprint;
            self.counts_untagged = untagged_count(estate, key);
            self.counts_unknown = unknown_count(estate, key);
            self.counts_grouping_key = pick_grouping_key(estate);
        }
        (self.counts_untagged, self.counts_unknown, self.counts_grouping_key.clone())
    }

    pub(super) fn get_key_scoped(&mut self, estate: &Estate, key: &str) -> (&Estate, u64) {
        let source = std::sync::Arc::downgrade(&estate.nodes);
        let source_fingerprint = crate::dag::estate::model::fingerprint(estate);
        if !self.key_source.ptr_eq(&source) || self.key_key != key || self.key_source_fingerprint != source_fingerprint {
            self.key_source = source;
            self.key_key.clear();
            self.key_key.push_str(key);
            self.key_graph = project_key_scoped(estate, key);
            self.key_source_fingerprint = source_fingerprint;
            self.key_fingerprint = tagged_fingerprint(&self.key_graph);
        }
        (&self.key_graph, self.key_fingerprint)
    }
}

fn project(estate: &Estate, query: &str) -> Estate {
    let graph = tags::project(
        &estate.nodes,
        query,
        Limits {
            nodes: MAX_ESTATE_NODES,
            memberships: MAX_EDGES,
        },
    );
    let nodes = graph
        .nodes
        .into_iter()
        .map(|node| match node {
            Node::Resource(row) => Row {
                key: row.key.clone(),
                kind: row.kind.clone(),
                account: row.account.clone(),
                region: row.region.clone(),
                id: row.id.clone(),
                name: row.name.clone(),
                last_changed_ms: row.last_changed_ms,
                ..Row::default()
            },
            Node::Hub(tag) => {
                let label = tag.label();
                Row {
                    key: tag.hub_id(),
                    kind: "AWS::Tags::SharedTag".into(),
                    id: label.clone(),
                    name: label,
                    ..Row::default()
                }
            }
        })
        .collect::<Vec<_>>();
    let edges = graph
        .memberships
        .into_iter()
        .map(|membership| Edge {
            from: membership.resource.key.clone(),
            to: membership.tag.hub_id(),
            label: "HAS_TAG".into(),
            provenance: "resource-tags".into(),
        })
        .collect();
    Estate {
        nodes: nodes.into(),
        edges,
        edges_truncated: graph.coverage == Coverage::Partial,
        ..Estate::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_read::model::ResourceTag;

    fn row(id: &str, tags: &[(&str, &str)]) -> Row {
        Row {
            key: id.into(),
            tags: tags
                .iter()
                .map(|(k, v)| ResourceTag {
                    key: (*k).into(),
                    value: (*v).into(),
                })
                .collect(),
            ..Row::default()
        }
    }

    #[test]
    fn cached_tags_follow_the_query_and_replaced_snapshot() {
        let mut estate = Estate {
            nodes: vec![row("one", &[("Team", "A")])].into(),
            ..Default::default()
        };
        let mut cache = Cache::default();
        let (graph, first) = cache.get(&estate, "Team");
        let nodes = graph.nodes.clone();
        assert!(std::sync::Arc::ptr_eq(
            &nodes,
            &cache.get(&estate, " Team ").0.nodes
        ));
        assert!(cache.get(&estate, "Team=B").0.nodes.is_empty());
        std::sync::Arc::make_mut(&mut estate.nodes).push(row("two", &[("Team", "B")]));
        let (next, second) = cache.get(&estate, "Team=B");
        assert_eq!(next.edges.len(), 1);
        assert_ne!(first, second);
        assert_eq!(cache.get(&estate, "Team").0.edges.len(), 2);
    }

    #[test]
    fn exact_hubs_share_memberships_without_resource_pairs() {
        let estate = Estate {
            nodes: vec![
                row("a", &[("Team", "Ops"), ("Team", "Ops")]),
                row("b", &[("Team", "Ops")]),
                row("c", &[("team", "Ops")]),
                row("d", &[("env", "prod")]),
                row("e", &[]),
            ]
            .into(),
            ..Estate::default()
        };
        let selected = project(&estate, " OPs ");
        assert_eq!(selected.nodes.len(), 5);
        assert_eq!(selected.edges.len(), 3);
        assert!(
            selected
                .edges
                .iter()
                .all(|edge| edge.to.starts_with(HUB) && !edge.from.starts_with(HUB))
        );
        assert_eq!(selected, project(&estate, "teaM"));
        assert_eq!(selected, project(&estate, "team=ops"));
        assert_eq!(project(&estate, "").edges.len(), 4);
        assert!(project(&estate, "absent").nodes.is_empty());
    }

    #[test]
    fn delimiter_and_empty_values_keep_distinct_identities() {
        let estate = Estate {
            nodes: vec![row("a", &[("a=b", ""), ("a", "b=")])].into(),
            ..Estate::default()
        };
        let result = project(&estate, "");
        assert_eq!(result.nodes.len(), 3);
        let labels: Vec<_> = result
            .nodes
            .iter()
            .skip(1)
            .map(|n| n.name.as_str())
            .collect();
        assert_eq!(labels, ["a%3Db=\"\"", "a=b="]);
        assert_eq!(result.edges.len(), 2);
        assert!(!result.edges_truncated);
    }

    #[test]
    fn node_limit_never_splits_a_membership() {
        let estate = Estate {
            nodes: (0..MAX_ESTATE_NODES)
                .map(|i| row(&i.to_string(), &[("team", "ops")]))
                .collect::<Vec<_>>()
                .into(),
            ..Estate::default()
        };
        let result = project(&estate, "");
        assert_eq!(result.nodes.len(), MAX_ESTATE_NODES);
        assert_eq!(result.edges.len(), MAX_ESTATE_NODES - 1);
        assert!(result.edges_truncated);
    }

    #[test]
    fn key_scoped_app_matches_exact_key_only() {
        let estate = Estate {
            nodes: vec![
                row("a", &[("app", "alpha")]),
                row("b", &[("app", "alpha")]),
                row("c", &[("app", "beta")]),
                row("d", &[("myapp", "alpha")]),
                row("e", &[("App", "alpha")]),
                row("f", &[("app", "beta")]),
                row("g", &[]),
            ]
            .into(),
            ..Estate::default()
        };
        let result = project_key_scoped(&estate, "app");
        assert_eq!(result.edges.len(), 4);
        assert_eq!(unknown_count(&estate, "app"), 3);
        let hubs: Vec<String> = result.nodes.iter().filter(|n| n.kind == "AWS::Tags::SharedTag").map(|n| n.name.clone()).collect();
        assert_eq!(hubs, ["app=alpha", "app=beta"]);
    }

    #[test]
    fn key_ranking_orders_by_use_with_alphabetical_tie_break() {
        let estate = Estate {
            nodes: vec![
                row("a", &[("zebra", "1"), ("app", "x")]),
                row("b", &[("app", "y"), ("zebra", "2")]),
                row("c", &[("app", "z")]),
            ]
            .into(),
            ..Estate::default()
        };
        assert_eq!(key_ranking(&estate), vec![("app".to_string(), 3), ("zebra".to_string(), 2)]);
    }

    #[test]
    fn pick_grouping_key_returns_most_used_key() {
        let estate = Estate {
            nodes: vec![
                row("a", &[("zebra", "1"), ("app", "x")]),
                row("b", &[("app", "y"), ("zebra", "2")]),
                row("c", &[("app", "z")]),
            ]
            .into(),
            ..Estate::default()
        };
        assert_eq!(pick_grouping_key(&estate), Some("app".to_string()));
    }

    #[test]
    fn unknown_and_untagged_counts_separate_never_collected_from_collected_without_key() {
        let mut collected = row("a", &[("team", "ops")]);
        collected.tag_observation = Some(inventory_read::model::StoredTagObservation {
            coverage: inventory_core::inventory::TagCoverage::Complete,
            observed_at_ms: 1,
            last_complete_at_ms: Some(1),
            sweep_id: "s1".into(),
            scope_key: None,
        });
        let estate = Estate {
            nodes: vec![row("b", &[("app", "alpha")]), collected, row("c", &[])]
                .into(),
            ..Estate::default()
        };
        assert_eq!(unknown_count(&estate, "app"), 1);
        assert_eq!(untagged_count(&estate, "app"), 1);
        assert_eq!(has_key_count(&estate, "app"), 1);
    }

    #[test]
    fn select_group_narrows_to_exact_key_value_and_counts_shown() {
        let estate = Estate {
            nodes: vec![
                row("a", &[("app", "alpha")]),
                row("b", &[("app", "alpha")]),
                row("c", &[("app", "beta")]),
                row("d", &[("myapp", "alpha")]),
            ]
            .into(),
            ..Estate::default()
        };
        let shown = select_group(&estate, "app", "alpha");
        assert_eq!(group_member_count(&shown), 2);
        assert_eq!(shown.nodes.iter().map(|n| n.key.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
    }

    #[test]
    fn counts_partition_every_resource_into_exactly_one_bucket() {
        let mut collected = row("a", &[("team", "ops")]);
        collected.tag_observation = Some(inventory_read::model::StoredTagObservation {
            coverage: inventory_core::inventory::TagCoverage::Complete,
            observed_at_ms: 1,
            last_complete_at_ms: Some(1),
            sweep_id: "s1".into(),
            scope_key: None,
        });
        let mut incomplete = row("b", &[("app", "alpha")]);
        incomplete.tag_observation = Some(inventory_read::model::StoredTagObservation {
            coverage: inventory_core::inventory::TagCoverage::Partial,
            observed_at_ms: 1,
            last_complete_at_ms: Some(1),
            sweep_id: "s1".into(),
            scope_key: None,
        });
        let estate = Estate {
            nodes: vec![collected, incomplete, row("c", &[("app", "beta")]), row("d", &[])].into(),
            ..Estate::default()
        };
        assert_eq!(has_key_count(&estate, "app"), 2);
        assert_eq!(untagged_count(&estate, "app"), 1);
        assert_eq!(unknown_count(&estate, "app"), 1);
        assert_eq!(has_key_count(&estate, "app") + untagged_count(&estate, "app") + unknown_count(&estate, "app"), estate.nodes.len());
    }

    #[test]
    fn tag_scope_label_omits_zero_parts_and_counts_resources_only() {
        let estate = Estate {
            nodes: vec![row("a", &[("app", "alpha")]), row("b", &[("app", "beta")]), row("c", &[("team", "ops")])].into(),
            ..Estate::default()
        };
        assert_eq!(resource_shown_count(&estate), 3);
        assert_eq!(tag_scope_label("app", 12, 3, 7), "Showing 12. 3 have no \"app\" tag. 7 have unknown tags.");
        assert_eq!(tag_scope_label("app", 12, 0, 7), "Showing 12. 7 have unknown tags.");
        assert_eq!(tag_scope_label("app", 12, 3, 0), "Showing 12. 3 have no \"app\" tag.");
        assert_eq!(tag_scope_label("app", 12, 0, 0), "Showing 12.");
    }

    fn complete_row(id: &str, tags: &[(&str, &str)]) -> Row {
        let mut resource = row(id, tags);
        resource.tag_observation = Some(inventory_read::model::StoredTagObservation {
            coverage: inventory_core::inventory::TagCoverage::Complete,
            observed_at_ms: 1,
            last_complete_at_ms: Some(1),
            sweep_id: "s1".into(),
            scope_key: None,
        });
        resource
    }

    #[test]
    fn counts_cache_updates_on_tag_only_change() {
        let original = Estate {
            nodes: vec![complete_row("a", &[])].into(),
            ..Estate::default()
        };
        let changed = Estate {
            nodes: vec![complete_row("a", &[("env", "prod")])].into(),
            ..Estate::default()
        };
        assert_eq!(
            crate::dag::estate::model::fingerprint(&original),
            crate::dag::estate::model::fingerprint(&changed)
        );
        let mut cache = Cache::default();
        assert_eq!(cache.counts_for(&original, "env"), (1, 0, None));
        let expected = (0, 0, Some("env".to_string()));
        assert_eq!(cache.counts_for(&changed, "env"), expected);
        assert_eq!(cache.counts_for(&changed, "env"), expected);
    }

    #[test]
    fn counts_cache_updates_on_coverage_only_change() {
        let original = Estate {
            nodes: vec![complete_row("a", &[])].into(),
            ..Estate::default()
        };
        let changed = Estate {
            nodes: vec![row("a", &[])].into(),
            ..Estate::default()
        };
        assert_eq!(
            crate::dag::estate::model::fingerprint(&original),
            crate::dag::estate::model::fingerprint(&changed)
        );
        let mut cache = Cache::default();
        assert_eq!(cache.counts_for(&original, "env"), (1, 0, None));
        assert_eq!(cache.counts_for(&changed, "env"), (0, 1, None));
        assert_eq!(cache.counts_for(&original, "env"), (1, 0, None));
    }

    #[test]
    fn key_scoped_cache_reuses_until_source_or_key_changes() {
        let estate = Estate {
            nodes: vec![row("a", &[("app", "alpha")]), row("b", &[("app", "beta")])].into(),
            ..Estate::default()
        };
        let mut cache = Cache::default();
        let (first, first_fp) = cache.get_key_scoped(&estate, "app");
        let first_nodes = first.nodes.clone();
        assert!(std::sync::Arc::ptr_eq(&first_nodes, &cache.get_key_scoped(&estate, "app").0.nodes));
        assert_ne!(first_fp, cache.get_key_scoped(&estate, "team").1);
        assert!(!std::sync::Arc::ptr_eq(&first_nodes, &cache.get_key_scoped(&estate, "app").0.nodes));
    }

    #[test]
    fn group_cache_second_call_hits_and_tag_only_change_misses() {
        let estate = Estate {
            nodes: vec![row("a", &[("app", "alpha")]), row("b", &[("app", "beta")])].into(),
            ..Estate::default()
        };
        let mut cache = Cache::default();
        let (first, first_fp) = cache.get_group(&estate, "app", "alpha");
        let first_nodes = first.nodes.clone();
        assert!(std::sync::Arc::ptr_eq(&first_nodes, &cache.get_group(&estate, "app", "alpha").0.nodes));
        assert_eq!(first_fp, cache.get_group(&estate, "app", "alpha").1);
        assert_ne!(first_fp, cache.get_group(&estate, "app", "beta").1);
        let tagged = Estate {
            nodes: std::sync::Arc::new(vec![row("a", &[("app", "alpha"), ("env", "prod")]), row("b", &[("app", "beta")])]),
            ..Estate::default()
        };
        assert_ne!(first_fp, cache.get_group(&tagged, "app", "alpha").1);
    }

    #[test]
    fn grouping_counts_counts_a_resource_in_both_values_of_one_key() {
        let estate = Estate {
            nodes: vec![
                row("a", &[("Team", "Ops"), ("Team", "Dev")]),
                row("b", &[("Team", "Ops")]),
            ]
            .into(),
            ..Estate::default()
        };
        let (groups, _, _) = grouping_counts(&estate, "Team");
        assert_eq!(groups.len(), 2);
        assert_eq!(groups.iter().find(|(value, _)| value == "Ops").map(|(_, count)| *count), Some(2));
        assert_eq!(groups.iter().find(|(value, _)| value == "Dev").map(|(_, count)| *count), Some(1));
    }

    #[test]
    fn tag_group_from_hub_round_trips_hub_id_to_key_value() {
        let hub = inventory_relationships::tags::TagPair { key: "app", value: "alpha" }.hub_id();
        assert_eq!(tag_group_from_hub(&hub), Some("app=alpha".to_string()));
        assert_eq!(tag_group_from_hub("a"), None);
        let empty_value = inventory_relationships::tags::TagPair { key: "apx", value: "" }.hub_id();
        assert_eq!(tag_group_from_hub(&empty_value), Some("apx=".to_string()));
        assert_eq!(tag_group_from_hub("tag-hub:9:apx"), None);
    }

    #[test]
    fn grouping_counts_every_resource_once_and_totals_match() {
        let estate = Estate {
            nodes: vec![
                row("a", &[("Team", "Ops")]),
                row("b", &[("Team", "Ops")]),
                row("c", &[("Team", "Dev")]),
                row("d", &[("env", "prod")]),
                row("e", &[]),
            ]
            .into(),
            ..Estate::default()
        };
        let (groups, untagged, unknown) = grouping_counts(&estate, "Team");
        let total: usize = groups.iter().map(|(_, count)| *count).sum::<usize>() + untagged + unknown;
        assert_eq!(total, estate.nodes.len());
        assert_eq!(groups.len(), 2);
    }

    #[test]
    fn tag_value_containing_equals_keeps_distinct_group() {
        let estate = Estate {
            nodes: vec![row("a", &[("Team", "Ops=Dev")]), row("b", &[("Team", "Ops")])].into(),
            ..Estate::default()
        };
        let (groups, _, _) = grouping_counts(&estate, "Team");
        assert_eq!(groups.len(), 2);
        assert!(groups.iter().any(|(value, _)| value == "Ops=Dev"));
    }

    fn membership_limit_marks_dense_maps_partial() {
        let estate = Estate {
            nodes: (0..=MAX_EDGES / 2)
                .map(|i| row(&i.to_string(), &[("team", "ops"), ("env", "prod")]))
                .collect::<Vec<_>>()
                .into(),
            ..Estate::default()
        };
        let result = project(&estate, "");
        assert_eq!(result.edges.len(), MAX_EDGES);
        assert_eq!(result.nodes.len(), MAX_EDGES / 2 + 2);
        assert!(result.edges_truncated);
    }
}
