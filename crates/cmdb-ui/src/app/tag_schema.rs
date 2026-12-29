use crate::data::Estate;
use crate::ontology::model::OntologyModel;
use inventory_read::model::TagFilter;
use inventory_relationships::tags::{self, Coverage, Limits};
use inventory_relationships::topology::{Dependency, Directory};

pub(super) fn filter(kind: &str) -> Option<TagFilter> {
    let (key, value) = tags::split_tag_kind(kind)?;
    Some(TagFilter {
        key,
        value: Some(value.to_owned()),
    })
}

pub(super) fn dependencies(estate: &Estate) -> (OntologyModel, Directory) {
    let edges = estate.edges.iter().map(|edge| Dependency {
        from: &edge.from,
        to: &edge.to,
        relation: &edge.label,
        source: &edge.provenance,
    });
    let coverage = if estate.edges_truncated {
        Coverage::Partial
    } else {
        Coverage::Complete
    };
    Directory::dependencies(&estate.nodes, edges, coverage)
}

pub(super) fn project(estate: &Estate, query: &str) -> (OntologyModel, Directory) {
    Directory::memberships(
        &estate.nodes,
        query,
        Limits {
            nodes: usize::MAX,
            memberships: crate::ontology::model::MAX_EDGES_SCANNED,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Row;
    use inventory_read::model::ResourceTag;

    #[test]
    fn shared_membership_is_distinct_and_reversible() {
        let tag = ResourceTag {
            key: "Owner=%3D".into(),
            value: "Blue=Team".into(),
        };
        let rows = ["A", "A", "B"]
            .into_iter()
            .enumerate()
            .map(|(i, kind)| Row {
                kind: kind.into(),
                id: i.to_string(),
                tags: vec![tag.clone(), tag.clone()],
                ..Row::default()
            })
            .collect::<Vec<_>>();
        let estate = Estate {
            nodes: rows.into(),
            ..Estate::default()
        };
        let (model, directory) = project(&estate, "bLuE");
        assert_eq!(model.kinds.len(), 3);
        assert_eq!(model.edges_scanned, 3);
        assert_eq!(model.relations.len(), 2);
        assert!(
            model
                .relations
                .iter()
                .all(|relation| directory.pairs(relation).len() == relation.count)
        );
        assert_eq!(
            model.relations.iter().map(|r| r.count).collect::<Vec<_>>(),
            [2, 1]
        );
        let filters = model
            .kinds
            .iter()
            .filter_map(|node| filter(&node.kind))
            .collect::<Vec<_>>();
        assert_eq!(
            filters,
            [TagFilter {
                key: tag.key,
                value: Some(tag.value)
            }]
        );
        assert_eq!(project(&estate, "OWNER").0, model);
        assert_eq!(project(&estate, "").0, model);
        assert!(project(&estate, "missing").0.kinds.is_empty());
    }
}
