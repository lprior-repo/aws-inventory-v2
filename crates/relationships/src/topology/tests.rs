use super::*;
use crate::tags::TagPair;
use alloc::vec;

#[derive(Debug)]
struct Fixture {
    key: &'static str,
    kind: &'static str,
    tags: &'static [(&'static str, &'static str)],
}

impl TaggedResource for Fixture {
    fn resource_key(&self) -> &str {
        self.key
    }
    fn coverage(&self) -> Coverage {
        Coverage::Complete
    }
    fn tags(&self) -> impl Iterator<Item = TagPair<'_>> {
        self.tags.iter().map(|(key, value)| TagPair { key, value })
    }
}

impl Resource for Fixture {
    fn kind(&self) -> &str {
        self.kind
    }
}

fn resources() -> [Fixture; 4] {
    [
        Fixture {
            key: "policy",
            kind: "AWS::IAM::Policy",
            tags: &[("Project", "Example"), ("Project", "Example")],
        },
        Fixture {
            key: "role-a",
            kind: "AWS::IAM::Role",
            tags: &[("Project", "Example")],
        },
        Fixture {
            key: "role-b",
            kind: "AWS::IAM::Role",
            tags: &[("Project", "Example-E2E")],
        },
        Fixture {
            key: "bucket",
            kind: "AWS::S3::Bucket",
            tags: &[],
        },
    ]
}

fn attached(to: &str) -> Dependency<'_> {
    Dependency {
        from: "policy",
        to,
        relation: "ATTACHED_TO",
        source: "policy entities",
    }
}

fn label(node: Node<'_, Fixture>) -> String {
    match node {
        Node::Resource(row) => row.key.into(),
        Node::Hub(pair) => pair.label(),
    }
}

#[test]
fn sample_budgets_never_change_edges_counts_or_coverage() {
    let rows = resources();
    for cap in [0, 1, 2, 50] {
        let projection = dependencies(
            &rows,
            [attached("role-a"), attached("role-b"), attached("excluded")],
            Coverage::Partial,
            cap,
        )
        .map_nodes(label);
        assert_eq!(projection.model.kinds.len(), 3);
        assert_eq!(projection.model.edges_scanned, 2);
        assert!(projection.model.truncated);
        assert_eq!(projection.model.relations.len(), 1);
        let relation = projection.model.relations.first();
        assert_eq!(relation.map(|r| r.count), Some(2));
        assert_eq!(
            relation.map(|r| r.by_source.clone()),
            Some(vec![("policy entities".into(), 2)])
        );
        let pairs = projection
            .samples
            .into_iter()
            .flat_map(|group| group.pairs)
            .collect::<Vec<_>>();
        assert_eq!(pairs.len(), cap.min(2));
        if cap != 0 {
            assert_eq!(pairs.first(), Some(&("policy".into(), "role-a".into())));
        }
    }
}

#[test]
fn duplicates_cannot_reassign_a_key_and_anonymous_records_are_never_linkable() {
    let mut rows = resources();
    if let Some(target) = rows.last_mut() {
        target.key = "role-a";
    }
    let projection = dependencies(
        &rows,
        [attached("role-a"), attached("")],
        Coverage::Complete,
        1,
    );
    assert_eq!(projection.model.edges_scanned, 1);
    assert_eq!(projection.model.kinds.len(), 2);
    assert_eq!(
        projection
            .model
            .relations
            .first()
            .map(|r| r.to_kind.as_str()),
        Some("AWS::IAM::Role")
    );
}

#[test]
fn fuzzy_search_preserves_distinct_exact_hubs_and_example_members() {
    let rows = resources();
    let graph = memberships(
        &rows,
        " project=exam ",
        Limits {
            nodes: 5,
            memberships: 3,
        },
        1,
    )
    .map_nodes(label);
    assert!(!graph.model.truncated);
    assert_eq!(graph.model.edges_scanned, 3);
    assert_eq!(graph.model.relations.len(), 3);
    let tags = graph
        .model
        .kinds
        .iter()
        .filter(|k| k.service == "Tags")
        .map(|k| (k.kind.as_str(), k.resources))
        .collect::<Vec<_>>();
    assert_eq!(
        tags,
        [
            ("Tag · Project=Example", 2),
            ("Tag · Project=Example-E2E", 1)
        ]
    );
    assert!(
        graph
            .samples
            .iter()
            .all(|group| group.relation == HAS_TAG && group.pairs.len() == 1)
    );
    assert!(
        graph
            .samples
            .iter()
            .any(|group| group.pairs.first() == Some(&("role-a".into(), "Project=Example".into())))
    );
    let limited = memberships(
        &rows,
        "",
        Limits {
            nodes: 5,
            memberships: 2,
        },
        0,
    );
    assert_eq!(limited.model.edges_scanned, 2);
    assert!(limited.model.truncated);
    assert!(limited.samples.is_empty());
}

#[test]
fn directory_indexes_every_directed_pair_and_isolated_member() {
    let rows = resources();
    let edges = [
        attached("role-a"),
        attached("role-b"),
        attached("missing"),
        Dependency {
            relation: "PERMISSIONS_BOUNDARY",
            ..attached("role-a")
        },
    ];
    let (model, directory) = Directory::dependencies(&rows, edges, Coverage::Complete);
    assert_eq!(
        directory.members("AWS::S3::Bucket"),
        &[Endpoint::Resource(3)]
    );
    assert_eq!(
        directory.members("AWS::IAM::Role"),
        &[Endpoint::Resource(1), Endpoint::Resource(2)]
    );
    for relation in &model.relations {
        let pairs = directory.pairs(relation);
        assert_eq!(pairs.len(), relation.count);
        assert_eq!(
            pairs.first(),
            Some(&(Endpoint::Resource(0), Endpoint::Resource(1)))
        );
        if relation.relation == "ATTACHED_TO" {
            assert_eq!(
                pairs.get(1),
                Some(&(Endpoint::Resource(0), Endpoint::Resource(2)))
            );
        }
    }
    assert_eq!(model.edges_scanned, 3);
}

#[test]
fn directory_resolves_exact_memberships_and_never_creates_a_resource_for_the_tag() {
    let rows = resources();
    let (model, directory) = Directory::memberships(
        &rows,
        "exa",
        Limits {
            nodes: 10,
            memberships: 3,
        },
    );
    assert_eq!(
        directory.members("Tag · Project=Example"),
        &[Endpoint::Resource(0), Endpoint::Resource(1)]
    );
    assert_eq!(
        directory.members("Tag · Project=Example-E2E"),
        &[Endpoint::Resource(2)]
    );
    for relation in &model.relations {
        let pairs = directory.pairs(relation);
        assert_eq!(pairs.len(), relation.count);
        assert!(pairs.iter().all(|(_, target)| *target == Endpoint::Tag));
    }
    assert_eq!(model.edges_scanned, 3);
}

#[test]
fn directory_does_not_truncate_to_sample_budget_and_excludes_unobserved_rows() {
    let rows = resources();
    let edges = (0..2560).map(|n| attached(if n % 2 == 0 { "role-a" } else { "role-b" }));
    let (model, directory) = Directory::dependencies(&rows, edges, Coverage::Partial);
    assert!(model.truncated);
    assert_eq!(
        model.relations.first().map(|r| directory.pairs(r).len()),
        Some(2560)
    );
    let (next_model, next_directory) = Directory::memberships(
        &rows,
        "",
        Limits {
            nodes: 10,
            memberships: 1,
        },
    );
    assert!(next_model.truncated);
    assert_eq!(
        next_directory.members("Tag · Project=Example"),
        &[Endpoint::Resource(0)]
    );
    assert!(next_directory.members("AWS::IAM::Role").is_empty());
}

#[test]
fn linked_members_union_both_directions_without_counting_parallel_roles_twice() {
    let rows = resources();
    let edges = [
        attached("role-a"),
        Dependency {
            relation: "BOUNDARY_FOR",
            ..attached("role-a")
        },
        Dependency {
            from: "role-a",
            to: "policy",
            relation: "REFERENCES",
            source: "record",
        },
        Dependency {
            from: "role-b",
            to: "bucket",
            relation: "USES",
            source: "record",
        },
    ];
    let (_, directory) = Directory::dependencies(&rows, edges, Coverage::Complete);
    assert_eq!(directory.linked("AWS::IAM::Policy", "AWS::IAM::Role"), &[1]);
    assert_eq!(directory.members("AWS::IAM::Role").len(), 2);
    assert_eq!(
        directory.links.get("AWS::IAM::Policy").map(BTreeMap::len),
        Some(1)
    );
    assert_eq!(directory.linked("AWS::IAM::Role", "AWS::IAM::Policy"), &[0]);
    assert_eq!(directory.linked("AWS::IAM::Role", "AWS::S3::Bucket"), &[3]);
}

#[test]
fn browsing_filters_on_either_endpoint_without_reversing_pairs_or_promoting_tag_hubs() {
    let rows = resources();
    let (model, directory) = Directory::dependencies(
        &rows,
        [attached("role-a"), attached("role-b")],
        Coverage::Complete,
    );
    for relation in &model.relations {
        assert_eq!(
            directory.browse(Browse::Relation(relation), |index| index == 2),
            vec![Entry {
                source: 0,
                destination: Some(2)
            }]
        );
        assert_eq!(
            directory
                .browse(Browse::Relation(relation), |index| index == 0)
                .len(),
            2
        );
        assert!(
            directory
                .browse(Browse::Relation(relation), |index| index == 3)
                .is_empty()
        );
    }
    assert_eq!(
        directory.browse(
            Browse::Linked {
                center: "AWS::IAM::Role",
                kind: "AWS::IAM::Policy"
            },
            |_| true
        ),
        vec![Entry::resource(0)]
    );
    assert_eq!(
        directory.browse(Browse::Kind("AWS::IAM::Role"), |index| index == 2),
        vec![Entry::resource(2)]
    );
    let (next_model, tags) = Directory::memberships(
        &rows,
        "Example",
        Limits {
            nodes: 5,
            memberships: 3,
        },
    );
    for relation in &next_model.relations {
        assert!(
            tags.browse(Browse::Relation(relation), |_| true)
                .iter()
                .all(|entry| entry.destination.is_none())
        );
    }
}

#[test]
fn every_page_matches_unbounded_browsing_and_preserves_endpoint_order() {
    let rows = resources();
    let (model, directory) = Directory::dependencies(
        &rows,
        [attached("role-b"), attached("role-a")],
        Coverage::Complete,
    );
    for scope in model.relations.iter().map(Browse::Relation).chain([
        Browse::Kind("AWS::IAM::Role"),
        Browse::Kind("missing"),
        Browse::Linked {
            center: "AWS::IAM::Policy",
            kind: "AWS::IAM::Role",
        },
        Browse::Linked {
            center: "AWS::IAM::Role",
            kind: "AWS::IAM::Policy",
        },
        Browse::Linked {
            center: "missing",
            kind: "AWS::IAM::Role",
        },
    ]) {
        let expected = directory.browse(scope, |_| true);
        for size in (1..=4).filter_map(NonZeroUsize::new) {
            for index in [0, 1, 2, usize::MAX] {
                let page = directory.page(scope, index, size);
                assert_eq!(page.total, expected.len());
                let range = crate::neighborhood::page(expected.len(), index, size).range;
                assert_eq!(page.entries, expected.get(range).unwrap_or_default());
            }
        }
    }
}
