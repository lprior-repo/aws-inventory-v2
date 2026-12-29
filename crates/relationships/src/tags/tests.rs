use super::*;

struct Resource<'a>(&'a str, &'a [(&'a str, &'a str)], Coverage);

impl TaggedResource for Resource<'_> {
    fn resource_key(&self) -> &str {
        self.0
    }
    fn coverage(&self) -> Coverage {
        self.2
    }
    fn tags(&self) -> impl Iterator<Item = TagPair<'_>> {
        self.1.iter().map(|(key, value)| TagPair { key, value })
    }
}

const FULL: Limits = Limits {
    nodes: 32,
    memberships: 32,
};

#[test]
fn tag_identity_round_trips_multibyte_keys_separators_and_empty_values() {
    for key in ["", "é🎛", "X=y", "X%3Dy", "a:b", "二=", "%25=", "team"] {
        for value in ["", "\"\"", "Ops=", "%3D", "☔:雪"] {
            let tag = TagPair { key, value };
            assert_eq!(TagPair::from_hub_id(&tag.hub_id()), Some(tag));
            assert_eq!(split_tag_kind(&tag.kind()), Some((key.into(), value)));
        }
    }
    for invalid in ["tag-hub:1:é", "tag-hub:55:x", "team=ops", "tag-hub:x:s"] {
        assert_eq!(TagPair::from_hub_id(invalid), None);
    }
}

#[test]
fn every_budget_observes_only_complete_memberships() {
    let resources = [
        Resource("a", &[("Team", "Ops"), ("Env", "prod")], Coverage::Complete),
        Resource("b", &[("Team", "Ops"), ("Env", "qa")], Coverage::Complete),
    ];
    for nodes in 0..=6 {
        for memberships in 0..=5 {
            let p = project(&resources, "", Limits { nodes, memberships });
            assert!(p.nodes.len() <= nodes);
            assert!(p.memberships.len() <= memberships);
            assert_eq!(
                p.coverage == Coverage::Complete,
                nodes >= 5 && memberships >= 4
            );
            for m in &p.memberships {
                assert!(
                    p.nodes
                        .iter()
                        .any(|n| matches!(n, Node::Resource(r) if r.0 == m.resource.0))
                );
                assert!(
                    p.nodes
                        .iter()
                        .any(|n| matches!(n, Node::Hub(tag) if *tag == m.tag))
                );
            }
            for node in &p.nodes {
                assert!(p.memberships.iter().any(|m| match node {
                    Node::Resource(r) => r.0 == m.resource.0,
                    Node::Hub(tag) => *tag == m.tag,
                }));
            }
        }
    }
}

#[test]
fn filtering_is_case_insensitive_but_membership_is_exact_and_distinct() {
    let resources = [
        Resource("a", &[("Team", "Ops"), ("Team", "Ops")], Coverage::Complete),
        Resource("a", &[("Team", "Ops")], Coverage::Complete),
        Resource("b", &[("Team", "Ops"), ("team", "ops")], Coverage::Complete),
        Resource("tag-hub:3:key", &[("test", "ops")], Coverage::Complete),
    ];
    let projection = project(&resources, " TEAM=OpS ", FULL);
    assert_eq!(projection.nodes.len(), 4);
    assert_eq!(projection.memberships.len(), 3);
    assert_eq!(projection.coverage, Coverage::Complete);
    assert_eq!(project(&resources, "absent", FULL).memberships.len(), 0);
}

#[test]
fn partial_input_stays_partial_even_without_matches() {
    let resources = [Resource("a", &[], Coverage::Partial)];
    assert_eq!(project(&resources, "no", FULL).coverage, Coverage::Partial);
}

#[test]
fn visited_matches_an_ordered_set_on_both_sides_of_the_mask() {
    let mut actual = Visited::default();
    let mut expected = BTreeSet::new();
    let limits = [
        usize::MAX,
        0,
        1,
        31,
        32,
        63,
        64,
        65,
        127,
        128,
        255,
        256,
        usize::MAX,
    ];
    for slot in limits.into_iter().chain(0..512).chain((0..512).rev()) {
        assert_eq!(actual.is_empty(), expected.is_empty());
        assert_eq!(actual.insert(slot), expected.insert(slot), "slot {slot}");
    }
}

#[test]
fn high_cardinality_tags_deduplicate_exact_keys_across_rows_and_leave_anonymous_rows_distinct() {
    let values: Vec<_> = (0..131).map(|i| format!("T={i}")).collect();
    let tags: Vec<_> = values
        .iter()
        .map(|value| ("Owner", value.as_str()))
        .collect();
    let rows = [
        Resource("first", &tags, Coverage::Complete),
        Resource("first", &tags, Coverage::Complete),
        Resource("second", &tags, Coverage::Complete),
        Resource("", &tags, Coverage::Complete),
        Resource("", &tags, Coverage::Complete),
    ];
    let exact = Limits {
        nodes: 135,
        memberships: 524,
    };
    let all = project(&rows, "", exact);
    assert_eq!(all.coverage, Coverage::Complete);
    assert_eq!(all.nodes.len(), exact.nodes);
    assert_eq!(all.memberships.len(), exact.memberships);
    for value in &values {
        assert_eq!(
            all.memberships
                .iter()
                .filter(|entry| entry.tag.value == value)
                .count(),
            4
        );
    }
    let partial = project(
        &rows,
        "",
        Limits {
            memberships: 523,
            ..exact
        },
    );
    assert_eq!(partial.coverage, Coverage::Partial);
    assert_eq!(partial.memberships.len(), 523);
}
