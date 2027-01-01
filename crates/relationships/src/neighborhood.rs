use crate::schema::{KindNode, KindRelation, OntologyModel};
use alloc::{collections::BTreeMap, string::String, vec::Vec};
use core::{cmp::Reverse, num::NonZeroUsize, ops::Range};

pub const IAM_ROLE: &str = "AWS::IAM::Role";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Automatic,
    All,
    Around(String),
}

impl View {
    #[must_use]
    pub fn center<'a>(&self, model: &'a OntologyModel) -> Option<&'a KindNode> {
        let by_kind = |name: &str| model.kinds.iter().find(|node| node.kind == name);
        match self {
            Self::All => None,
            Self::Around(kind) => by_kind(kind),
            Self::Automatic => automatic_center(model),
        }
    }
}

fn automatic_center(model: &OntologyModel) -> Option<&KindNode> {
    let mut degree = BTreeMap::<&str, usize>::new();
    for relation in &model.relations {
        for kind in [&relation.from_kind, &relation.to_kind] {
            let count = degree.entry(kind).or_default();
            *count = count.saturating_add(1);
        }
    }
    model
        .kinds
        .iter()
        .filter(|node| node.resources > 0)
        .filter_map(|node| Some((node, *degree.get(node.kind.as_str())?)))
        .max_by_key(|&(node, count)| {
            (
                node.kind == IAM_ROLE,
                count,
                node.resources,
                Reverse(&node.kind),
            )
        })
        .map(|(node, _)| node)
}

fn relation_other<'a>(relation: &'a KindRelation, kind: &str) -> Option<&'a str> {
    let other = if relation.from_kind == kind {
        &relation.to_kind
    } else if relation.to_kind == kind {
        &relation.from_kind
    } else {
        return None;
    };
    Some(other.as_str())
}

#[derive(Debug)]
pub struct Neighborhood<'a> {
    pub center: &'a KindNode,
    pub neighbors: Vec<&'a KindNode>,
    pub relations: Vec<(usize, &'a KindRelation)>,
}

impl<'a> Neighborhood<'a> {
    #[must_use]
    pub fn of(model: &'a OntologyModel, center: &'a KindNode) -> Self {
        let mut related = BTreeMap::<&str, usize>::new();
        let mut relations = Vec::new();
        for (index, relation) in model.relations.iter().enumerate() {
            let Some(other) = relation_other(relation, &center.kind) else {
                continue;
            };
            relations.push((index, relation));
            let count = related.entry(other).or_default();
            *count = count.saturating_add(relation.count);
        }
        let mut neighbors: Vec<_> = model
            .kinds
            .iter()
            .filter(|node| node.kind != center.kind && related.contains_key(node.kind.as_str()))
            .collect();
        neighbors.sort_by_key(|node| {
            (
                node.service != center.service,
                Reverse(related.get(node.kind.as_str()).copied().unwrap_or_default()),
                &node.kind,
            )
        });
        Self {
            center,
            neighbors,
            relations,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub range: Range<usize>,
    pub previous: Option<usize>,
    pub next: Option<usize>,
}

#[must_use]
pub fn page(total: usize, requested: usize, size: NonZeroUsize) -> Page {
    let width = size.get();
    let index = requested.min(total.saturating_sub(1).div_euclid(size.get()));
    let start = index.saturating_mul(width);
    let end = start.saturating_add(width).min(total);
    Page {
        range: start..end,
        previous: index.checked_sub(1),
        next: (end < total).then(|| index.saturating_add(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::SchemaFold;
    use alloc::vec;

    #[test]
    fn a_role_view_preserves_parallel_links_direction_and_real_model_indices() {
        let mut fold = SchemaFold::new(&[
            (IAM_ROLE.into(), 2),
            ("AWS::IAM::ManagedPolicy".into(), 3),
            ("AWS::Lambda::Function".into(), 12),
            ("AWS::S3::Bucket".into(), 3),
            ("AWS::EC2::Instance".into(), 2),
        ]);
        for (from, name, to) in [
            ("AWS::Lambda::Function", "ASSUMES_ROLE", IAM_ROLE),
            ("AWS::IAM::ManagedPolicy", "ATTACHED_TO", IAM_ROLE),
            ("AWS::IAM::ManagedPolicy", "BOUNDARY_FOR", IAM_ROLE),
            (IAM_ROLE, "TRUSTS", IAM_ROLE),
            (IAM_ROLE, "USES", "AWS::S3::Bucket"),
            ("AWS::EC2::Instance", "USES", "AWS::S3::Bucket"),
        ] {
            fold.add(from, name, to, "observed");
        }
        let model = fold.finish(false, None);
        assert!(View::All.center(&model).is_none());
        let center = View::Automatic.center(&model);
        assert_eq!(center.map(|node| node.kind.as_str()), Some(IAM_ROLE));
        if let Some(present_center) = center {
            let view = Neighborhood::of(&model, present_center);
            assert_eq!(
                view.neighbors
                    .iter()
                    .map(|node| node.kind.as_str())
                    .collect::<Vec<_>>(),
                vec![
                    "AWS::IAM::ManagedPolicy",
                    "AWS::Lambda::Function",
                    "AWS::S3::Bucket"
                ]
            );
            assert_eq!(view.relations.len(), 5);
            for (index, relation) in view.relations {
                assert_eq!(model.relations.get(index), Some(relation));
                assert!(relation.to_kind == IAM_ROLE || relation.from_kind == IAM_ROLE);
            }
        }
    }

    #[test]
    fn unconnected_or_missing_kinds_do_not_manufacture_a_relationship() {
        let model = SchemaFold::new(&[(IAM_ROLE.into(), 1)]).finish(false, None);
        assert!(View::Automatic.center(&model).is_none());
        assert!(View::Around("missing".into()).center(&model).is_none());
        assert!(View::Around(IAM_ROLE.into()).center(&model).is_some());
    }

    #[test]
    fn pagination_covers_every_pair_and_clamps_on_refresh_without_overflow() {
        let Some(width) = NonZeroUsize::new(5) else {
            return;
        };
        assert_eq!(
            page(0, usize::MAX, width),
            Page {
                range: 0..0,
                previous: None,
                next: None
            }
        );
        assert_eq!(
            page(6, usize::MAX, width),
            Page {
                range: 5..6,
                previous: Some(0),
                next: None
            }
        );
        assert_eq!(page(usize::MAX, usize::MAX, width).range.end, usize::MAX);
        let mut visited = Vec::new();
        let mut index = Some(0);
        while let Some(number) = index {
            let current = page(2560, number, width);
            visited.extend(current.range);
            index = current.next;
        }
        assert!(visited.into_iter().eq(0..2560));
    }
}

#[cfg(test)]
mod invariant_tests;
