use crate::data::Estate;
use crate::ontology::model::{OntologyModel, RelationSample, SchemaFold};
use inventory_read::model::{GraphNode, TagFilter};
use std::collections::{BTreeMap, BTreeSet};

const PREFIX: &str = "Tag · ";
const RELATION: &str = "has tag";

fn hub(key: &str, value: &str) -> String {
    let key = key.replace('%', "%25").replace('=', "%3D");
    format!("{PREFIX}{key}={value}")
}

pub(super) fn filter(kind: &str) -> Option<TagFilter> {
    let (key, value) = kind.strip_prefix(PREFIX)?.split_once('=')?;
    Some(TagFilter {
        key: key.replace("%3D", "=").replace("%25", "%"),
        value: Some(value.to_owned()),
    })
}

pub(super) fn project(estate: &Estate, query: &str) -> (OntologyModel, Vec<RelationSample>) {
    let needle = query.trim().to_lowercase();
    let mut counts = BTreeMap::<String, usize>::new();
    let mut samples = BTreeMap::new();
    let mut fold = SchemaFold::default();
    let mut truncated = false;
    for row in estate.nodes.iter() {
        truncated |= row.tags_truncated;
        let mut seen = BTreeSet::new();
        for tag in &row.tags {
            if !needle.is_empty()
                && !format!("{}={}", tag.key, tag.value)
                    .to_lowercase()
                    .contains(&needle)
            {
                continue;
            }
            if !seen.insert((&tag.key, &tag.value)) {
                continue;
            }
            let target = hub(&tag.key, &tag.value);
            let count = counts.entry(target.clone()).or_default();
            *count = count.saturating_add(1);
            fold.add(&row.kind, RELATION, &target, "resource tags");
            let sample = samples
                .entry((&row.kind, target.clone()))
                .or_insert_with(|| RelationSample {
                    from_kind: row.kind.clone(),
                    relation: RELATION.into(),
                    to_kind: target.clone(),
                    pairs: Vec::new(),
                });
            if sample.pairs.len() < 5 {
                sample.pairs.push((
                    GraphNode {
                        account: row.account.clone(),
                        region: row.region.clone(),
                        kind: row.kind.clone(),
                        id: row.id.clone(),
                    },
                    GraphNode {
                        account: String::new(),
                        region: String::new(),
                        kind: target,
                        id: format!("{}={}", tag.key, tag.value),
                    },
                ));
            }
        }
        if !seen.is_empty() {
            let count = counts.entry(row.kind.clone()).or_default();
            *count = count.saturating_add(1);
        }
    }
    let mut model = fold.finish(truncated, None);
    for node in &mut model.kinds {
        node.resources = counts.get(&node.kind).copied().unwrap_or_default();
        if node.kind.starts_with(PREFIX) {
            node.service = "Tags".into();
        }
    }
    (model, samples.into_values().collect())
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
        let (model, samples) = project(&estate, "bLuE");
        assert_eq!(model.kinds.len(), 3);
        assert_eq!(model.edges_scanned, 3);
        assert_eq!(samples.len(), 2);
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
