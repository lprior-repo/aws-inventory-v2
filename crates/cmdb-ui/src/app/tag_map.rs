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
