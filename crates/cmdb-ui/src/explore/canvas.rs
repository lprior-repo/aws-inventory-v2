use std::collections::{BTreeMap, BTreeSet};

use super::{ExploreGraph, Hood, HoodEdge, HoodNode, View};
use crate::data::{Edge, Graph, Row};

pub const STACK_PREFIX: &str = "stack:";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub expanded: BTreeSet<String>,
    pub pinned: BTreeSet<String>,
    pub stacks: BTreeMap<String, usize>,
    pub found: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeAction {
    Select(String),
    Expand(String),
    Unfold(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub resources: usize,
    pub relationships: usize,
    pub expanded: usize,
    pub loaded: usize,
    pub loaded_relationships: usize,
}

pub const NODE_LIMIT: usize = super::MAX_NODES;

#[must_use]
pub fn is_stack(id: &str) -> bool {
    id.starts_with(STACK_PREFIX)
}

#[must_use]
pub fn is_relationship(edge: &Edge) -> bool {
    !is_stack(&edge.from) && !is_stack(&edge.to)
}

#[must_use]
pub fn click_action(id: &str) -> NodeAction {
    NodeAction::Select(id.to_owned())
}

#[must_use]
pub fn open_action(id: &str) -> NodeAction {
    if is_stack(id) {
        NodeAction::Unfold(id.to_owned())
    } else {
        NodeAction::Expand(id.to_owned())
    }
}

#[must_use]
pub fn drawn(view: &View) -> (Graph, Marks) {
    let mut marks = Marks::default();
    let nodes = view
        .nodes
        .iter()
        .map(|node| {
            if node.expanded {
                marks.expanded.insert(node.id.clone());
            }
            if node.pinned {
                marks.pinned.insert(node.id.clone());
            }
            if let Some(count) = node.stack {
                marks.stacks.insert(node.id.clone(), count);
            }
            Row {
                key: node.id.clone(),
                id: node.id.clone(),
                name: node.name.clone(),
                kind: node.kind.clone(),
                ..Row::default()
            }
        })
        .collect();
    let edges = view
        .edges
        .iter()
        .map(|edge| Edge {
            from: edge.from.clone(),
            to: edge.to.clone(),
            label: edge.relation.clone(),
            provenance: edge.source.clone(),
        })
        .collect();
    let graph = Graph {
        nodes,
        edges,
        truncated: view.truncated,
        postgres_fallback: view.postgres_fallback,
        tags_truncated: view.tags_truncated,
        ..Graph::default()
    };
    (graph, marks)
}

#[must_use]
pub fn seed_hood(graph: &Graph, root: &Row) -> Hood {
    let mut hood = Hood::for_root(graph, &root.key);
    if !hood.nodes.iter().any(|node| node.id == root.key) {
        hood.nodes.insert(
            0,
            HoodNode {
                id: root.key.clone(),
                aws_id: root.id.clone(),
                name: root.name.clone(),
                kind: root.kind.clone(),
            },
        );
    }
    hood
}

#[must_use]
pub fn totals(graph: &ExploreGraph) -> Totals {
    let mut totals = Totals {
        resources: graph.nodes.keys().filter(|id| graph.drawn(id)).count(),
        loaded: graph.nodes.len(),
        expanded: graph.expanded.len(),
        ..Totals::default()
    };
    for edge in &graph.edges {
        count_relationship(graph, edge, &mut totals);
    }
    totals
}

fn count_relationship(graph: &ExploreGraph, edge: &HoodEdge, totals: &mut Totals) {
    if !graph.nodes.contains_key(&edge.from) || !graph.nodes.contains_key(&edge.to) {
        return;
    }
    totals.loaded_relationships = totals.loaded_relationships.saturating_add(1);
    if graph.hidden_relations.contains(&edge.relation)
        || !graph.drawn(&edge.from)
        || !graph.drawn(&edge.to)
    {
        return;
    }
    totals.relationships = totals.relationships.saturating_add(1);
}

fn count(value: usize) -> String {
    crate::naming::grouped(u64::try_from(value).unwrap_or(u64::MAX))
}

pub const DRAWN_LIMIT_NOTE: &str = "limit of 600 reached";
pub const HELD_LIMIT_NOTE: &str = "limit of 10,000 loaded reached";

#[must_use]
pub fn limit_note(drawn: usize, held: usize) -> Option<&'static str> {
    if held >= super::budget::MAX_HELD {
        Some(HELD_LIMIT_NOTE)
    } else if drawn >= NODE_LIMIT {
        Some(DRAWN_LIMIT_NOTE)
    } else {
        None
    }
}

#[must_use]
pub fn status_uses_warning(limit: Option<&str>) -> bool {
    limit.is_some()
}

#[must_use]
pub fn status_text(totals: Totals, truncated: bool, limit: Option<&str>) -> String {
    let shown = |visible, loaded, one, many| {
        let all = crate::naming::items(loaded, one, many);
        if loaded > visible {
            format!("{} of {all}", count(visible))
        } else {
            all
        }
    };
    let mut text = format!(
        "{} · {} · {} expanded",
        shown(totals.resources, totals.loaded, "resource", "resources"),
        shown(
            totals.relationships,
            totals.loaded_relationships,
            "relationship",
            "relationships"
        ),
        count(totals.expanded),
    );
    if truncated {
        text.push_str(" · some neighbours not loaded");
    }
    if let Some(note) = limit {
        text.push_str(" · ");
        text.push_str(note);
    }
    text
}

#[must_use]
pub fn crumb_text(name: &str, max: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max {
        return name.to_owned();
    }
    let kept: String = chars.iter().take(max.saturating_sub(1)).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::support::{fan, link, neighbourhood, node};
    use crate::explore::{ViewEdge, ViewNode};

    fn view_node(id: &str) -> ViewNode {
        ViewNode {
            id: id.to_owned(),
            name: format!("name-{id}"),
            kind: "Svc".to_owned(),
            expanded: false,
            pinned: false,
            stack: None,
        }
    }

    #[test]
    fn given_clicks_and_opens_when_mapped_then_click_selects_and_open_expands_or_unfolds() {
        assert_eq!(
            click_action("vpc-1"),
            NodeAction::Select("vpc-1".to_owned())
        );
        assert_eq!(open_action("vpc-1"), NodeAction::Expand("vpc-1".to_owned()));
        assert_eq!(
            open_action("stack:vpc-1:IN_VPC:in:Subnet"),
            NodeAction::Unfold("stack:vpc-1:IN_VPC:in:Subnet".to_owned())
        );
    }

    #[test]
    fn given_resource_ids_when_drawn_then_ids_stay_the_same_across_merges() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", 2));
        let first = graph.visible();
        graph.merge(&neighbourhood(
            "n000",
            vec![node("n000", "Node"), node("leaf", "Leaf")],
            vec![link("n000", "leaf", "uses")],
        ));
        let second = graph.visible();

        let (before, _) = drawn(&first);
        let (after, _) = drawn(&second);

        let ids =
            |g: &Graph| -> Vec<String> { g.nodes.iter().map(|row| row.key.clone()).collect() };
        for id in ids(&before) {
            assert!(ids(&after).contains(&id), "{id} lost its id");
        }
        assert!(ids(&after).contains(&"leaf".to_owned()));
    }

    #[test]
    fn given_stack_expanded_and_pinned_when_drawn_then_marks_follow_the_nodes() {
        let view = View {
            nodes: vec![
                ViewNode {
                    expanded: true,
                    pinned: true,
                    ..view_node("hub")
                },
                ViewNode {
                    name: "+13 more".to_owned(),
                    stack: Some(13),
                    ..view_node("stack:hub:uses:out:Svc")
                },
            ],
            edges: vec![ViewEdge {
                from: "hub".to_owned(),
                to: "stack:hub:uses:out:Svc".to_owned(),
                relation: "uses".to_owned(),
                source: "model".to_owned(),
            }],
            ..View::default()
        };

        let (graph, marks) = drawn(&view);

        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(
            graph.edges.first().map(|edge| edge.label.as_str()),
            Some("uses")
        );
        assert!(marks.expanded.contains("hub"));
        assert!(marks.pinned.contains("hub"));
        assert_eq!(marks.stacks.get("stack:hub:uses:out:Svc"), Some(&13));
    }

    #[test]
    fn given_an_empty_view_when_drawn_then_nothing_is_drawn_and_nothing_is_marked() {
        let (graph, marks) = drawn(&View::default());

        assert!(graph.nodes.is_empty());
        assert!(graph.edges.is_empty());
        assert_eq!(marks, Marks::default());
    }

    #[test]
    fn given_empty_load_when_seeded_then_the_selected_root_is_still_present() {
        let root = Row {
            key: "k1".to_owned(),
            name: "web".to_owned(),
            kind: "AWS::EC2::Instance".to_owned(),
            ..Row::default()
        };

        let hood = seed_hood(&Graph::default(), &root);

        assert_eq!(hood.root, "k1");
        assert_eq!(hood.nodes.len(), 1);
        assert_eq!(
            hood.nodes.first().map(|node| node.name.as_str()),
            Some("web")
        );
    }

    #[test]
    fn given_graph_under_both_limits_when_noted_then_no_limit_note_is_shown() {
        assert_eq!(limit_note(10, 100), None);
    }

    #[test]
    fn given_drawn_at_the_display_limit_when_noted_then_the_600_note_is_shown() {
        assert_eq!(limit_note(NODE_LIMIT, 100), Some(DRAWN_LIMIT_NOTE));
    }

    #[test]
    fn given_held_at_the_cap_when_noted_then_the_held_note_is_shown() {
        assert_eq!(
            limit_note(10, super::super::budget::MAX_HELD),
            Some(HELD_LIMIT_NOTE)
        );
    }

    #[test]
    fn given_limit_cleared_by_collapsing_when_noted_again_then_the_note_goes() {
        assert!(limit_note(NODE_LIMIT, 100).is_some());
        assert_eq!(limit_note(NODE_LIMIT - 1, 100), None);
    }

    #[test]
    fn given_a_limit_note_when_status_is_coloured_then_the_warning_token_applies() {
        assert!(status_uses_warning(Some(DRAWN_LIMIT_NOTE)));
        assert!(!status_uses_warning(None));
    }

    #[test]
    fn given_totals_when_status_worded_then_it_follows_the_brief_template() {
        let totals = Totals {
            resources: 2986,
            relationships: 41,
            expanded: 3,
            loaded: 2986,
            loaded_relationships: 41,
        };

        assert_eq!(
            status_text(totals, false, None),
            "2,986 resources · 41 relationships · 3 expanded"
        );
        assert_eq!(
            status_text(totals, true, Some(HELD_LIMIT_NOTE)),
            "2,986 resources · 41 relationships · 3 expanded · some neighbours not loaded · limit of 10,000 loaded reached"
        );
    }

    #[test]
    fn given_folded_members_when_worded_then_loaded_count_is_separate_from_drawn() {
        let totals = Totals {
            resources: 13,
            relationships: 13,
            expanded: 1,
            loaded: 4_013,
            loaded_relationships: 4_012,
        };
        assert_eq!(
            status_text(totals, false, None),
            "13 of 4,013 resources · 13 of 4,012 relationships · 1 expanded"
        );
    }

    #[test]
    fn given_a_seeded_graph_when_totalled_then_edges_between_stored_resources_count_once() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", 13));
        graph.toggle_pin("hub");

        let totals = totals(&graph);

        assert_eq!(totals.resources, 9);
        assert_eq!(totals.loaded, 14);
        assert_eq!(totals.relationships, 8);
        assert_eq!(totals.loaded_relationships, 13);
        assert_eq!(totals.expanded, 1);
    }

    #[test]
    fn folded_fan_counts_only_visible_resource_links_and_preserves_loaded_totals() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("role", "function", "Function", 2_556));
        let status = |next_graph: &ExploreGraph| status_text(totals(next_graph), false, None);
        assert_eq!(
            status(&graph),
            "9 of 2,557 resources · 8 of 2,556 relationships · 1 expanded"
        );
        graph.set_relation_hidden("uses", true);
        assert_eq!(
            status(&graph),
            "9 of 2,557 resources · 0 of 2,556 relationships · 1 expanded"
        );
        graph.set_kind_hidden("Function", true);
        assert_eq!(
            status(&graph),
            "1 of 2,557 resources · 0 of 2,556 relationships · 1 expanded"
        );
        graph.set_kind_hidden("Function", false);
        graph.set_relation_hidden("uses", false);
        assert_eq!(totals(&graph).relationships, 8);
    }

    #[test]
    fn given_long_and_non_ascii_names_when_cut_then_no_byte_slicing_happens() {
        assert_eq!(crumb_text("École", 10), "École");
        assert_eq!(crumb_text("Ééééééééééé", 4), "Ééé…");
        assert_eq!(crumb_text("", 4), "");
    }
}
