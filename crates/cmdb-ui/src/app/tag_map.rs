use crate::dag::estate::layout::MAX_ESTATE_NODES;
use crate::data::{Edge, Estate, Row};
use std::collections::HashSet;

const HUB: &str = "tag-hub:";
const MAX_EDGES: usize = 20_000;

pub(super) fn project(estate: &Estate, query: &str) -> Estate {
    let query = query.trim().to_lowercase();
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut included = HashSet::new();
    let mut memberships = HashSet::new();
    let mut truncated = false;
    'rows: for row in estate.nodes.iter() {
        if row.key.starts_with(HUB) {
            continue;
        }
        truncated |= row.tags_truncated;
        for tag in &row.tags {
            let label = format!("{}={}", tag.key, tag.value);
            if !query.is_empty() && !label.to_lowercase().contains(&query) {
                continue;
            }
            if !memberships.insert((&row.key, &tag.key, &tag.value)) {
                continue;
            }
            let hub = format!("{HUB}{}:{}{}", tag.key.len(), tag.key, tag.value);
            let needed =
                usize::from(!included.contains(&row.key))
                    .saturating_add(usize::from(!included.contains(&hub)));
            if edges.len() == MAX_EDGES || MAX_ESTATE_NODES.saturating_sub(nodes.len()) < needed {
                truncated = true;
                break 'rows;
            }
            if included.insert(row.key.clone()) {
                nodes.push(row.clone());
            }
            if included.insert(hub.clone()) {
                nodes.push(Row {
                    key: hub.clone(),
                    kind: "AWS::Tags::SharedTag".into(),
                    id: label.clone(),
                    name: label,
                    ..Row::default()
                });
            }
            edges.push(Edge {
                from: row.key.clone(),
                to: hub,
                label: "HAS_TAG".into(),
                provenance: "resource-tags".into(),
            });
        }
    }
    Estate {
        nodes: nodes.into(),
        edges,
        edges_truncated: truncated,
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
