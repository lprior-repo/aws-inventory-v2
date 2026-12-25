//! The explorer's drawing bridge: the drawn view as the loader's graph type the
//! canvas reads, the marks the canvas paints on top, the status wording, and the
//! action each click, double-click or Enter asks for. Nothing here touches widgets.

use std::collections::{BTreeMap, BTreeSet};

use super::{ExploreGraph, Hood, HoodNode, View};
use crate::data::{Edge, Graph, Row};

/// Id prefix of stack nodes (`fold` builds them as `stack:<root>:<relation>:<direction>:<kind>`).
pub const STACK_PREFIX: &str = "stack:";

/// What the canvas paints on top of the drawn graph, keyed by drawn node id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub expanded: BTreeSet<String>,
    pub pinned: BTreeSet<String>,
    /// Folded member count of each stack node.
    pub stacks: BTreeMap<String, usize>,
    /// Drawn nodes the find box matches; they get a ring.
    pub found: BTreeSet<String>,
}

/// What a click, double-click or Enter on a drawn node asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeAction {
    /// Selects the node: the inspector follows, nothing is loaded.
    Select(String),
    /// Loads the node's neighbourhood and merges it into the explorer.
    Expand(String),
    /// Brings a folded stack's next members out.
    Unfold(String),
}

/// Totals shown in the explorer status line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// Resources drawn on the canvas (folded members and stack nodes excluded).
    pub resources: usize,
    pub relationships: usize,
    pub expanded: usize,
    /// Every resource the explorer holds, folded members included.
    pub loaded: usize,
}

/// Most resources one explorer holds; the status says so once it is reached.
pub const NODE_LIMIT: usize = super::MAX_NODES;

pub fn is_stack(id: &str) -> bool {
    id.starts_with(STACK_PREFIX)
}

/// A single click selects a node and never loads anything.
pub fn click_action(id: &str) -> NodeAction {
    NodeAction::Select(id.to_owned())
}

/// A double-click or Enter expands a resource and unfolds a stack.
pub fn open_action(id: &str) -> NodeAction {
    if is_stack(id) {
        NodeAction::Unfold(id.to_owned())
    } else {
        NodeAction::Expand(id.to_owned())
    }
}

/// The drawn graph plus its marks. Ids are resource keys or stack ids, so a node
/// keeps its id across merges.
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
        ..Graph::default()
    };
    (graph, marks)
}

/// The neighbourhood the loader returned, with the root guaranteed present: a
/// failed or empty load still seeds the explorer with the selected resource.
pub fn seed_hood(graph: &Graph, root: &Row) -> Hood {
    let mut hood = Hood::from_loaded(graph).unwrap_or_else(|| Hood {
        root: root.key.clone(),
        ..Hood::default()
    });
    hood.root = root.key.clone();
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

pub fn totals(graph: &ExploreGraph) -> Totals {
    Totals {
        resources: graph
            .visible()
            .nodes
            .iter()
            .filter(|node| node.stack.is_none())
            .count(),
        loaded: graph.nodes.len(),
        relationships: graph
            .legend()
            .relations
            .iter()
            .map(|row| row.count)
            .fold(0_usize, usize::saturating_add),
        expanded: graph.expanded.len(),
    }
}

/// Plain wording for a count, with thousands separators.
fn count(value: usize) -> String {
    crate::naming::grouped(u64::try_from(value).unwrap_or(u64::MAX))
}

/// Note once the displayed-resource limit is reached.
pub const DRAWN_LIMIT_NOTE: &str = "limit of 600 reached";
/// Note once the held-resource cap refuses further loads.
pub const HELD_LIMIT_NOTE: &str = "limit of 10,000 loaded reached";

/// The limit note for a graph with `drawn` resources and stacks on the canvas and
/// `held` stored resources. Derived from the graph each time: once a limit no longer
/// bites (collapsing below it), the note goes. Held takes precedence, since it is the
/// one that refuses loads.
pub fn limit_note(drawn: usize, held: usize) -> Option<&'static str> {
    if held >= super::budget::MAX_HELD {
        Some(HELD_LIMIT_NOTE)
    } else if drawn >= NODE_LIMIT {
        Some(DRAWN_LIMIT_NOTE)
    } else {
        None
    }
}

/// `<n> resources · <m> relationships · <k> expanded`, then a note when a load
/// was cut short and the limit note for the graph, when one applies.
pub fn status_text(totals: Totals, truncated: bool, limit: Option<&str>) -> String {
    let mut text = format!(
        "{} resources · {} relationships · {} expanded",
        count(totals.resources),
        count(totals.relationships),
        count(totals.expanded),
    );
    if totals.loaded > totals.resources {
        text.push_str(&format!(" · {} loaded", count(totals.loaded)));
    }
    if truncated {
        text.push_str(" · some neighbours not loaded");
    }
    if let Some(note) = limit {
        text.push_str(" · ");
        text.push_str(note);
    }
    text
}

/// A trail crumb's text: the name, cut to `max` characters with an ellipsis.
/// Counts characters, never bytes, so non-ASCII names stay whole.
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
    fn given_totals_when_status_worded_then_it_follows_the_brief_template() {
        let totals = Totals {
            resources: 2986,
            relationships: 41,
            expanded: 3,
            loaded: 2986,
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
        };
        assert_eq!(
            status_text(totals, false, None),
            "13 resources · 13 relationships · 1 expanded · 4,013 loaded"
        );
    }

    #[test]
    fn given_a_seeded_graph_when_totalled_then_edges_between_stored_resources_count_once() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", 13));
        graph.toggle_pin("hub");

        let totals = totals(&graph);

        // Drawn resources exclude folded members; every stored resource counts as loaded.
        assert_eq!(totals.resources, 9);
        assert_eq!(totals.loaded, 14);
        assert_eq!(totals.relationships, 13);
        assert_eq!(totals.expanded, 1);
    }

    #[test]
    fn given_long_and_non_ascii_names_when_cut_then_no_byte_slicing_happens() {
        assert_eq!(crumb_text("École", 10), "École");
        assert_eq!(crumb_text("Ééééééééééé", 4), "Ééé…");
        assert_eq!(crumb_text("", 4), "");
    }
}
