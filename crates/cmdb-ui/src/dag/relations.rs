//! Relationship lineage for the graph focus mode.

use std::collections::BTreeMap;

use super::graph::DagGraph;

/// Fewest edges sharing one end and one relation text that are named by a
/// single bundled chip instead of one chip per edge.
const BUNDLE_MIN: usize = 3;

/// Where along its edge a label's chip belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelAnchor {
    /// One edge: the chip sits on the curve's middle.
    Middle,
    /// Names every edge converging on `to`: the chip sits by the target.
    Target,
    /// Names every edge leaving `from`: the chip sits by the source.
    Source,
}

/// What links one focused node pair, e.g. `in-vpc · aws`, or a bundle of
/// same-named edges sharing one end, e.g. `in-vpc · aws ×18`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeLabel {
    pub from: usize,
    pub to: usize,
    pub text: String,
    pub anchor: LabelAnchor,
}

/// Labels every edge whose two ends are both `related`, so focus mode can say
/// how resources relate, not only that they do. Parallel relations between
/// one pair merge into a single label (`contains / in-vpc · aws`); a fan of
/// `BUNDLE_MIN` or more same-named edges into (or out of) one node shares
/// one counted label, so a VPC with 18 members shows one chip, not 18.
pub fn relation_labels(graph: &DagGraph, related: &[bool]) -> Vec<EdgeLabel> {
    let marked = |index: usize| related.get(index).copied().unwrap_or(false);
    let mut pairs: BTreeMap<(usize, usize), Vec<String>> = BTreeMap::new();
    for edge in graph.edges() {
        if edge.relation.is_empty() || !marked(edge.from) || !marked(edge.to) {
            continue;
        }
        let text = if edge.provenance.is_empty() {
            edge.relation.clone()
        } else {
            format!("{} · {}", edge.relation, edge.provenance)
        };
        let texts = pairs.entry((edge.from, edge.to)).or_default();
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    let labels: Vec<EdgeLabel> = pairs
        .into_iter()
        .map(|((from, to), texts)| EdgeLabel {
            from,
            to,
            text: texts.join(" / "),
            anchor: LabelAnchor::Middle,
        })
        .collect();
    bundled(labels)
}

/// Collapses each fan of at least `BUNDLE_MIN` same-text labels sharing a
/// target (first) or, among the rest, a source into its first label, counted.
fn bundled(labels: Vec<EdgeLabel>) -> Vec<EdgeLabel> {
    // Per label: the fan it joined, as (anchor, first member, members).
    let mut groups: Vec<Option<(LabelAnchor, usize, usize)>> = vec![None; labels.len()];
    for anchor in [LabelAnchor::Target, LabelAnchor::Source] {
        // (shared end, text) → (members, first member)
        let mut fans: BTreeMap<(usize, &str), (usize, usize)> = BTreeMap::new();
        for (index, label) in labels.iter().enumerate() {
            if groups.get(index).is_some_and(Option::is_some) {
                continue;
            }
            let fan = fans
                .entry((shared_end(label, anchor), label.text.as_str()))
                .or_insert((0, index));
            fan.0 = fan.0.saturating_add(1);
        }
        for (index, label) in labels.iter().enumerate() {
            let Some(&(members, first)) =
                fans.get(&(shared_end(label, anchor), label.text.as_str()))
            else {
                continue;
            };
            if let Some(group) = groups.get_mut(index)
                && group.is_none()
                && members >= BUNDLE_MIN
            {
                *group = Some((anchor, first, members));
            }
        }
    }
    let mut out = Vec::with_capacity(labels.len());
    for (index, mut label) in labels.into_iter().enumerate() {
        match groups.get(index).copied().flatten() {
            None => out.push(label),
            Some((anchor, first, members)) if first == index => {
                label.text = format!("{} ×{members}", label.text);
                label.anchor = anchor;
                out.push(label);
            }
            Some(_) => {}
        }
    }
    out
}

fn shared_end(label: &EdgeLabel, anchor: LabelAnchor) -> usize {
    match anchor {
        LabelAnchor::Source => label.from,
        LabelAnchor::Target | LabelAnchor::Middle => label.to,
    }
}

/// Marks every node on a directed path through `root`: its ancestors
/// (containment parents, resources that point at it) and its descendants
/// (resources it points at, tags it carries).
///
/// Direction matters: walking containment edges in both directions would
/// climb to the account and back down into every sibling resource.
pub fn lineage(graph: &DagGraph, root: usize) -> Vec<bool> {
    let count = graph.nodes().len();
    let mut marked = vec![false; count];
    if root >= count {
        return marked;
    }
    let mut outgoing = vec![Vec::new(); count];
    let mut incoming = vec![Vec::new(); count];
    for edge in graph.edges() {
        if let Some(list) = outgoing.get_mut(edge.from) {
            list.push(edge.to);
        }
        if let Some(list) = incoming.get_mut(edge.to) {
            list.push(edge.from);
        }
    }
    walk(&outgoing, root, &mut marked);
    // Fresh marks: the downstream walk already marked the root, which would
    // stop the upstream walk before it left the root.
    let mut upstream = vec![false; count];
    walk(&incoming, root, &mut upstream);
    for (mark, up) in marked.iter_mut().zip(upstream) {
        *mark |= up;
    }
    marked
}

fn walk(adjacency: &[Vec<usize>], root: usize, marked: &mut [bool]) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let Some(mark) = marked.get_mut(node) else {
            continue;
        };
        if *mark {
            continue;
        }
        *mark = true;
        if let Some(next) = adjacency.get(node) {
            stack.extend(next.iter().copied());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dag::graph::NodeKind;

    fn ids(graph: &DagGraph, marked: &[bool]) -> Vec<String> {
        marked
            .iter()
            .enumerate()
            .filter(|(_, mark)| **mark)
            .filter_map(|(index, _)| graph.node(index).map(|node| node.id().to_owned()))
            .collect()
    }

    /// account → region → kind → {vpc, a, b}; a → vpc (overlay); a → tag.
    fn sample() -> (DagGraph, usize, usize) {
        let mut graph = DagGraph::default();
        let mut add = |kind, id: &str| graph.add_node(kind, id, id).unwrap_or(usize::MAX);
        let account = add(NodeKind::Account, "account");
        let region = add(NodeKind::Region, "region");
        let kind = add(NodeKind::Kind, "kind");
        let vpc = add(NodeKind::Ec2, "vpc");
        let a = add(NodeKind::Ec2, "a");
        let b = add(NodeKind::Ec2, "b");
        let tag = add(NodeKind::Tag, "tag");
        for (from, to) in [
            (account, region),
            (region, kind),
            (kind, vpc),
            (kind, a),
            (kind, b),
        ] {
            graph.add_hierarchy_edge(from, to, "contains".to_owned());
        }
        graph.add_overlay_edge(a, vpc, "in-vpc".to_owned(), "aws".to_owned());
        graph.add_overlay_edge(a, tag, "tagged".to_owned(), "aws".to_owned());
        (graph, a, vpc)
    }

    #[test]
    fn resource_lineage_excludes_containment_siblings() {
        let (graph, a, _) = sample();
        let marked = lineage(&graph, a);
        assert_eq!(
            ids(&graph, &marked),
            ["account", "region", "kind", "vpc", "a", "tag"]
        );
    }

    #[test]
    fn target_lineage_includes_resources_pointing_at_it() {
        let (graph, _, vpc) = sample();
        let marked = lineage(&graph, vpc);
        assert_eq!(
            ids(&graph, &marked),
            ["account", "region", "kind", "vpc", "a"]
        );
    }

    #[test]
    fn out_of_range_root_marks_nothing() {
        let (graph, _, _) = sample();
        assert!(lineage(&graph, 99).iter().all(|mark| !mark));
    }

    #[test]
    fn labels_name_each_related_edge_and_merge_parallel_relations() {
        let (mut graph, a, vpc) = sample();
        graph.add_overlay_edge(a, vpc, "routes-to".to_owned(), String::new());
        let marked = lineage(&graph, a);
        let named: Vec<(String, String, String)> = relation_labels(&graph, &marked)
            .into_iter()
            .map(|label| {
                let id = |index| graph.node(index).map_or("?", |node| node.id()).to_owned();
                (id(label.from), id(label.to), label.text)
            })
            .collect();
        let expect =
            |from: &str, to: &str, text: &str| (from.to_owned(), to.to_owned(), text.to_owned());
        assert_eq!(
            named,
            [
                expect("account", "region", "contains"),
                expect("region", "kind", "contains"),
                expect("kind", "vpc", "contains"),
                expect("kind", "a", "contains"),
                expect("a", "vpc", "in-vpc · aws / routes-to"),
                expect("a", "tag", "tagged · aws"),
            ]
        );
    }

    fn label(from: usize, to: usize, text: &str) -> EdgeLabel {
        EdgeLabel {
            from,
            to,
            text: text.to_owned(),
            anchor: LabelAnchor::Middle,
        }
    }

    #[test]
    fn fan_in_of_same_named_edges_shares_one_counted_label_by_the_target() {
        // Members 1..=4 are IN_VPC of 0; 5 is something else; 6 → 7 is unrelated.
        let mut labels: Vec<EdgeLabel> = (1..=4).map(|from| label(from, 0, "IN_VPC")).collect();
        labels.push(label(5, 0, "ASSOCIATED_WITH"));
        labels.push(label(6, 7, "IN_VPC"));
        assert_eq!(
            bundled(labels),
            [
                EdgeLabel {
                    anchor: LabelAnchor::Target,
                    ..label(1, 0, "IN_VPC ×4")
                },
                label(5, 0, "ASSOCIATED_WITH"),
                label(6, 7, "IN_VPC"),
            ]
        );
    }

    #[test]
    fn fan_out_bundles_only_edges_no_fan_in_claimed() {
        // 0 → {1,2,3} "contains" fans out; 1 also receives two more
        // "contains", so 0 → 1 joins 1's fan-in and the fan-out keeps two,
        // below the bundle size: they stay single labels.
        let labels = vec![
            label(0, 1, "contains"),
            label(0, 2, "contains"),
            label(0, 3, "contains"),
            label(8, 1, "contains"),
            label(9, 1, "contains"),
        ];
        assert_eq!(
            bundled(labels),
            [
                EdgeLabel {
                    anchor: LabelAnchor::Target,
                    ..label(0, 1, "contains ×3")
                },
                label(0, 2, "contains"),
                label(0, 3, "contains"),
            ]
        );
        let fan_out: Vec<EdgeLabel> = (1..=3).map(|to| label(0, to, "contains")).collect();
        assert_eq!(
            bundled(fan_out),
            [EdgeLabel {
                anchor: LabelAnchor::Source,
                ..label(0, 1, "contains ×3")
            }]
        );
    }
}
