//! Explorer state: the resources and relations merged so far, and the view
//! choices the canvas, legend and search read (pins, hidden kinds and relations,
//! trail). Merging and folding live in the sibling `fold` module.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::Graph;
pub use crate::data::GroupTotal;

/// Most entries the trail keeps; the oldest is dropped first.
const TRAIL_CAP: usize = 32;
/// Most matches one search returns.
const FIND_CAP: usize = 50;

/// A neighbourhood as the explorer takes it: a neutral copy of what the graph
/// loader returns. `root` is the resource key of the expanded node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hood {
    pub root: String,
    pub nodes: Vec<HoodNode>,
    pub edges: Vec<HoodEdge>,
    /// True counts per neighbour group. Empty means unknown: members are all there is.
    pub totals: Vec<GroupTotal>,
    /// Whether `totals` are lower bounds (the store's edge window was reached).
    pub totals_partial: bool,
    pub truncated: bool,
}

/// The next bounded read that brings more members of one stack from the store:
/// members of `kind` reached from `root` by `relation`, in stable key order, skipping `offset`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRequest {
    pub root: String,
    pub relation: String,
    pub outgoing: bool,
    pub kind: String,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct HoodNode {
    pub id: String,
    pub aws_id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct HoodEdge {
    pub from: String,
    pub to: String,
    pub relation: String,
    pub source: String,
}

impl Hood {
    /// The neighbourhood the graph worker loaded, or `None` when the load names
    /// no root node.
    pub fn from_loaded(graph: &Graph) -> Option<Self> {
        let root = graph.tag_root.clone()?;
        let nodes = graph
            .nodes
            .iter()
            .map(|row| HoodNode {
                id: row.key.clone(),
                aws_id: row.id.clone(),
                name: row.name.clone(),
                kind: row.kind.clone(),
            })
            .collect();
        let edges = graph
            .edges
            .iter()
            .map(|edge| HoodEdge {
                from: edge.from.clone(),
                to: edge.to.clone(),
                relation: edge.label.clone(),
                source: edge.provenance.clone(),
            })
            .collect();
        Some(Self {
            root,
            nodes,
            edges,
            totals: graph.group_totals.clone(),
            totals_partial: graph.group_totals_partial,
            truncated: graph.truncated,
        })
    }
}

/// What one merge changed. `folded` counts neighbours hidden inside stacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merge {
    pub added_nodes: usize,
    pub added_edges: usize,
    pub folded: usize,
    pub limit_reached: bool,
}

/// A resource the explorer has stored. `seen_from` lists the expanded roots whose
/// neighbourhoods contained it; `stack` is set while it is folded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Node {
    pub(super) name: String,
    pub(super) kind: String,
    /// The raw AWS id (for example `i-123`), which search also matches.
    pub(super) aws_id: String,
    pub(super) seen_from: BTreeSet<String>,
    pub(super) stack: Option<String>,
    /// Stack ids of every neighbour group this resource belongs to, folded or not: one
    /// per root and relation that reaches it.
    pub(super) groups: BTreeSet<String>,
}

/// Neighbours of one kind folded under one expanded root, by stack id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stack {
    pub(super) kind: String,
    /// Folded members held in memory, unfolded first.
    pub(super) members: Vec<String>,
    /// The expanded root the group hangs off, and the group's edge shape.
    pub(super) root: String,
    pub(super) relation: String,
    pub(super) outgoing: bool,
    /// True member count of the group, when the loader counted it.
    pub(super) total: Option<usize>,
    /// Members of the group fetched from the store so far; the next page starts here.
    pub(super) loaded: usize,
    /// The total is a lower bound; the stack label shows it with a trailing `+`.
    pub(super) partial: bool,
}

/// Members of the group still hidden: the true total minus those shown, or, when the
/// total is unknown, the folded members in memory.
pub(super) fn remaining(stack: &Stack, visible: usize) -> usize {
    match stack.total {
        Some(total) => total.saturating_sub(visible),
        None => stack.members.len(),
    }
}

/// The short, friendly kind a stack shows: `AWS::EC2::SecurityGroup` is `Security group`.
pub(super) fn short_kind(kind: &str) -> String {
    let mut friendly = String::new();
    crate::naming::write_friendly_kind(kind, &mut friendly);
    friendly.rsplit(" · ").next().unwrap_or_default().to_owned()
}

/// Shown members per stack group, counted over the resources not folded.
pub(super) fn visible_counts(nodes: &BTreeMap<String, Node>) -> BTreeMap<&str, usize> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for node in nodes.values().filter(|node| node.stack.is_none()) {
        for group in &node.groups {
            let count = counts.entry(group.as_str()).or_insert(0);
            *count = count.saturating_add(1);
        }
    }
    counts
}

#[derive(Clone, Debug, Default)]
pub struct ExploreGraph {
    pub(super) nodes: BTreeMap<String, Node>,
    pub(super) stacks: BTreeMap<String, Stack>,
    pub(super) edges: BTreeSet<HoodEdge>,
    pub(super) root: Option<String>,
    pub(super) expanded: BTreeSet<String>,
    pub(super) pinned: BTreeSet<String>,
    pub(super) trail: Vec<String>,
    pub(super) hidden_kinds: BTreeSet<String>,
    pub(super) hidden_relations: BTreeSet<String>,
    /// Whether any merged neighbourhood was cut short by the loader's query limits.
    pub(super) truncated: bool,
    /// Whether the last unfold stopped short because the node budget was full.
    pub(super) at_limit: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub nodes: Vec<ViewNode>,
    pub edges: Vec<ViewEdge>,
}

/// A drawn node. A stack node has an id starting `stack:`, a `+<n> more` name and
/// `stack: Some(n)` where `n` is the number of members still folded in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewNode {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub expanded: bool,
    pub pinned: bool,
    pub stack: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewEdge {
    pub from: String,
    pub to: String,
    pub relation: String,
    pub source: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Legend {
    pub kinds: Vec<LegendRow>,
    pub relations: Vec<LegendRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegendRow {
    pub name: String,
    pub count: usize,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeighbourGroup {
    pub relation: String,
    pub outgoing: bool,
    pub kind: String,
    pub members: Vec<String>,
}

impl ExploreGraph {
    /// Drawn resources plus stack nodes; this is what `MAX_NODES` bounds. Folded
    /// members count as zero until they are unfolded.
    pub fn node_count(&self) -> usize {
        self.nodes
            .values()
            .filter(|node| node.stack.is_none())
            .count()
            .saturating_add(self.stacks.len())
    }

    pub fn is_empty(&self) -> bool {
        self.node_count() == 0
    }

    /// Whether any merged neighbourhood reported truncation.
    pub fn any_truncated(&self) -> bool {
        self.truncated
    }

    /// Whether the last `unfold` stopped short because the node budget was full.
    pub fn at_limit(&self) -> bool {
        self.at_limit
    }

    /// Whether `id` is a stored resource (folded or not) or a stack node.
    pub(super) fn stored(&self, id: &str) -> bool {
        self.nodes.contains_key(id) || self.stacks.contains_key(id)
    }

    /// Kind of `id` when it is drawn: a shown resource or a stack. Ignores hidden kinds.
    pub(super) fn shown_kind(&self, id: &str) -> Option<&str> {
        match self.nodes.get(id) {
            Some(node) => node.stack.is_none().then_some(node.kind.as_str()),
            None => self.stacks.get(id).map(|stack| stack.kind.as_str()),
        }
    }

    pub(super) fn drawn(&self, id: &str) -> bool {
        self.shown_kind(id)
            .is_some_and(|kind| !self.hidden_kinds.contains(kind))
    }

    /// Name of a stored resource, or empty when it is not stored.
    fn name_of(&self, id: &str) -> &str {
        self.nodes.get(id).map_or("", |node| node.name.as_str())
    }

    /// The drawn graph: hidden kinds, hidden relations and any edge with an
    /// undrawn endpoint are left out. Folded members are not drawn; their stack is.
    pub fn visible(&self) -> View {
        let mut nodes: Vec<ViewNode> = self
            .nodes
            .iter()
            .filter(|(id, _)| self.drawn(id.as_str()))
            .map(|(id, node)| ViewNode {
                id: id.clone(),
                name: node.name.clone(),
                kind: node.kind.clone(),
                expanded: self.expanded.contains(id),
                pinned: self.pinned.contains(id),
                stack: None,
            })
            .collect();
        let visible = visible_counts(&self.nodes);
        nodes.extend(
            self.stacks
                .iter()
                .filter(|(id, _)| self.drawn(id.as_str()))
                .map(|(id, stack)| {
                    let count = remaining(stack, visible.get(id.as_str()).copied().unwrap_or(0));
                    let plus = if stack.partial { "+" } else { "" };
                    ViewNode {
                        id: id.clone(),
                        name: format!("+{count}{plus} · {}", short_kind(&stack.kind)),
                        kind: stack.kind.clone(),
                        expanded: false,
                        pinned: false,
                        stack: Some(count),
                    }
                }),
        );
        let edges = self
            .edges
            .iter()
            .filter(|edge| {
                !self.hidden_relations.contains(&edge.relation)
                    && self.drawn(&edge.from)
                    && self.drawn(&edge.to)
            })
            .map(|edge| ViewEdge {
                from: edge.from.clone(),
                to: edge.to.clone(),
                relation: edge.relation.clone(),
                source: edge.source.clone(),
            })
            .collect();
        View { nodes, edges }
    }

    /// Kinds and relations with counts, hidden ones included so they can be
    /// switched back on.
    ///
    /// Counting rule: a relation's count is the number of stored edges between two
    /// stored resources. A folded member's own edge is stored, so each folded member
    /// is counted once, and the drawn stack edge (one per stack) stands for those
    /// edges and is not counted again. Kind counts include folded members.
    pub fn legend(&self) -> Legend {
        let kinds = tally(self.nodes.values().map(|node| node.kind.as_str()))
            .into_iter()
            .map(|(name, count)| LegendRow {
                name: name.to_owned(),
                count,
                hidden: self.hidden_kinds.contains(name),
            })
            .collect();
        let relations = tally(
            self.edges
                .iter()
                .filter(|edge| {
                    self.nodes.contains_key(&edge.from) && self.nodes.contains_key(&edge.to)
                })
                .map(|edge| edge.relation.as_str()),
        )
        .into_iter()
        .map(|(name, count)| LegendRow {
            name: name.to_owned(),
            count,
            hidden: self.hidden_relations.contains(name),
        })
        .collect();
        Legend {
            kinds: ranked(kinds),
            relations: ranked(relations),
        }
    }

    /// Ids of drawn resources whose name, id, or aws_id contains `query`, ignoring case.
    pub fn find(&self, query: &str) -> Vec<String> {
        let needle = query.to_lowercase();
        self.nodes
            .iter()
            .filter(|(id, node)| {
                self.drawn(id.as_str())
                    && (node.name.to_lowercase().contains(&needle)
                        || id.to_lowercase().contains(&needle)
                        || node.aws_id.to_lowercase().contains(&needle))
            })
            .map(|(id, _)| id.clone())
            .take(FIND_CAP)
            .collect()
    }

    /// Neighbours of `id` grouped by relation, direction and kind, folded members
    /// included. Members sort by name.
    pub fn neighbours(&self, id: &str) -> Vec<NeighbourGroup> {
        let mut groups: BTreeMap<(String, bool, String), Vec<String>> = BTreeMap::new();
        for edge in &self.edges {
            let (other, outgoing) = if edge.from == id {
                (edge.to.as_str(), true)
            } else if edge.to == id {
                (edge.from.as_str(), false)
            } else {
                continue;
            };
            let Some(node) = self.nodes.get(other) else {
                continue;
            };
            groups
                .entry((edge.relation.clone(), outgoing, node.kind.clone()))
                .or_default()
                .push(other.to_owned());
        }
        groups
            .into_iter()
            .map(|((relation, outgoing, kind), mut members)| {
                members.sort_by(|a, b| self.name_of(a).cmp(self.name_of(b)).then_with(|| a.cmp(b)));
                members.dedup();
                NeighbourGroup {
                    relation,
                    outgoing,
                    kind,
                    members,
                }
            })
            .collect()
    }

    /// Flips the pin on a stored resource; returns whether it is now pinned.
    pub fn toggle_pin(&mut self, id: &str) -> bool {
        if self.pinned.remove(id) {
            return false;
        }
        if !self.nodes.contains_key(id) {
            return false;
        }
        self.pinned.insert(id.to_owned());
        true
    }

    /// Appends `id` to the trail unless it is already the last entry.
    pub fn visit(&mut self, id: &str) {
        if self.trail.last().map(String::as_str) == Some(id) {
            return;
        }
        self.trail.push(id.to_owned());
        if self.trail.len() > TRAIL_CAP {
            self.trail.remove(0);
        }
    }

    pub fn trail(&self) -> &[String] {
        &self.trail
    }

    /// Drops the newest trail entry and returns the one now newest, which the
    /// caller selects. Nothing is dropped below one entry.
    pub fn step_back(&mut self) -> Option<String> {
        if self.trail.len() < 2 {
            return None;
        }
        self.trail.pop();
        self.trail.last().cloned()
    }

    /// Whether `id` is a stored resource or stack, folded or drawn.
    pub fn contains(&self, id: &str) -> bool {
        self.stored(id)
    }

    /// The resource the explorer was seeded from.
    pub fn root(&self) -> Option<&str> {
        self.root.as_deref()
    }

    /// Name of a stored resource; empty when it is not stored.
    pub fn name(&self, id: &str) -> &str {
        self.name_of(id)
    }

    pub fn set_kind_hidden(&mut self, kind: &str, hidden: bool) {
        if hidden {
            self.hidden_kinds.insert(kind.to_owned());
        } else {
            self.hidden_kinds.remove(kind);
        }
    }

    pub fn set_relation_hidden(&mut self, relation: &str, hidden: bool) {
        if hidden {
            self.hidden_relations.insert(relation.to_owned());
        } else {
            self.hidden_relations.remove(relation);
        }
    }
}

/// Counts each name; names come back in sorted order.
fn tally<'a>(names: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, usize> {
    let mut counts = BTreeMap::new();
    for name in names {
        let count: &mut usize = counts.entry(name).or_default();
        *count = count.saturating_add(1);
    }
    counts
}

/// Largest count first, then name.
fn ranked(mut rows: Vec<LegendRow>) -> Vec<LegendRow> {
    rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    rows
}

/// Plain wording for where an edge came from; unknown sources read as collector records.
pub fn source_words(source: &str) -> &'static str {
    match source {
        "model" => "Stated by the AWS API model",
        "reviewed-rule" => "From a reviewed reference rule",
        "inferred-exact" => "Inferred from an exact identifier match",
        _ => "Recorded by the collector",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Edge, Graph, Row};
    use crate::explore::support::{fan, link, neighbourhood, node};

    fn seeded(root: &str, neighbours: &[(&str, &str)]) -> ExploreGraph {
        let mut nodes = vec![node(root, "Root")];
        let mut edges = Vec::new();
        for (id, kind) in neighbours {
            nodes.push(node(id, kind));
            edges.push(link(root, id, "uses"));
        }
        let mut graph = ExploreGraph::default();
        graph.seed(&neighbourhood(root, nodes, edges));
        graph
    }

    #[test]
    fn given_loaded_graph_when_converted_then_keys_names_and_labels_carry_over()
    -> Result<(), Box<dyn std::error::Error>> {
        let graph = Graph {
            tag_root: Some("k1".to_owned()),
            nodes: vec![Row {
                key: "k1".to_owned(),
                id: "i-1".to_owned(),
                name: "web".to_owned(),
                kind: "AWS::EC2::Instance".to_owned(),
                ..Row::default()
            }],
            edges: vec![Edge {
                from: "k1".to_owned(),
                to: "k2".to_owned(),
                label: "uses".to_owned(),
                provenance: "model".to_owned(),
            }],
            truncated: true,
            ..Graph::default()
        };

        let hood = Hood::from_loaded(&graph).ok_or("loaded graph names no root")?;

        assert_eq!(hood.root, "k1");
        assert!(hood.truncated);
        assert_eq!(
            hood.nodes,
            vec![HoodNode {
                id: "k1".to_owned(),
                aws_id: "i-1".to_owned(),
                name: "web".to_owned(),
                kind: "AWS::EC2::Instance".to_owned(),
            }]
        );
        assert_eq!(hood.edges, vec![link("k1", "k2", "uses")]);
        Ok(())
    }

    #[test]
    fn given_loaded_graph_without_root_when_converted_then_none() {
        assert_eq!(Hood::from_loaded(&Graph::default()), None);
    }

    #[test]
    fn given_empty_graph_when_viewed_then_view_and_legend_are_empty() {
        let graph = ExploreGraph::default();

        assert!(graph.is_empty());
        assert_eq!(graph.node_count(), 0);
        assert_eq!(graph.visible(), View::default());
        assert_eq!(graph.legend(), Legend::default());
        assert!(graph.find("anything").is_empty());
    }

    #[test]
    fn given_hidden_kind_when_viewed_then_nodes_and_edges_leave_view_but_stay_in_legend()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = seeded("root", &[("db", "Db"), ("svc", "Svc")]);

        graph.set_kind_hidden("Db", true);
        let view = graph.visible();
        let legend = graph.legend();

        let ids: Vec<&str> = view.nodes.iter().map(|node| node.id.as_str()).collect();
        assert_eq!(ids, vec!["root", "svc"]);
        assert!(view.edges.iter().all(|edge| edge.to != "db"));
        let db = legend
            .kinds
            .iter()
            .find(|row| row.name == "Db")
            .ok_or("Db kind missing from legend")?;
        assert!(db.hidden);
        assert_eq!(db.count, 1);
        graph.set_kind_hidden("Db", false);
        assert_eq!(graph.visible().nodes.len(), 3);
        Ok(())
    }

    #[test]
    fn given_hidden_relation_when_viewed_then_endpoints_stay() {
        let mut graph = seeded("root", &[("a", "Svc")]);

        graph.set_relation_hidden("uses", true);
        let view = graph.visible();

        assert_eq!(view.nodes.len(), 2);
        assert!(view.edges.is_empty());
    }

    #[test]
    fn given_non_ascii_names_when_searched_then_match_ignores_case()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = ExploreGraph::default();
        let mut cafe = node("k1", "Svc");
        cafe.name = "École".to_owned();
        graph.seed(&neighbourhood(
            "root",
            vec![node("root", "Root"), cafe],
            Vec::new(),
        ));

        assert_eq!(graph.find("ÉCO"), vec!["k1".to_owned()]);
        assert!(graph.find("zzz").is_empty());
        Ok(())
    }

    #[test]
    fn given_repeated_visit_when_visited_then_immediate_repeat_is_dropped() {
        let mut graph = ExploreGraph::default();

        graph.visit("a");
        graph.visit("a");
        graph.visit("b");
        graph.visit("a");

        assert_eq!(graph.trail(), ["a", "b", "a"].map(str::to_owned));
    }

    #[test]
    fn given_forty_visits_when_visited_then_trail_keeps_last_thirty_two() {
        let mut graph = ExploreGraph::default();

        for index in 0..40 {
            graph.visit(&format!("n{index}"));
        }

        assert_eq!(graph.trail().len(), TRAIL_CAP);
        assert_eq!(graph.trail().first().map(String::as_str), Some("n8"));
        assert_eq!(graph.trail().last().map(String::as_str), Some("n39"));
    }

    #[test]
    fn given_each_source_when_worded_then_plain_phrase() {
        assert_eq!(source_words("model"), "Stated by the AWS API model");
        assert_eq!(
            source_words("reviewed-rule"),
            "From a reviewed reference rule"
        );
        assert_eq!(
            source_words("inferred-exact"),
            "Inferred from an exact identifier match"
        );
        assert_eq!(source_words("anything-else"), "Recorded by the collector");
    }

    #[test]
    fn given_resource_when_pin_toggled_then_state_flips_and_unknown_ids_refuse() {
        let mut graph = seeded("root", &[("a", "Svc")]);

        assert!(graph.toggle_pin("a"));
        assert!(!graph.toggle_pin("a"));
        assert!(!graph.toggle_pin("missing"));
    }

    #[test]
    fn given_folded_members_when_neighbours_listed_then_they_are_included() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", 13));

        let groups = graph.neighbours("hub");

        assert_eq!(groups.len(), 1);
        assert_eq!(groups.first().map(|group| group.members.len()), Some(13));
        assert!(
            groups
                .first()
                .is_some_and(|group| group.outgoing && group.kind == "Node")
        );
    }

    #[test]
    fn given_thirteen_neighbours_with_five_folded_when_legend_counted_then_every_member_counts() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", 13));

        let legend = graph.legend();

        let uses = legend.relations.iter().find(|row| row.name == "uses");
        assert_eq!(uses.map(|row| row.count), Some(13));
        let node = legend.kinds.iter().find(|row| row.name == "Node");
        assert_eq!(node.map(|row| row.count), Some(13));
    }

    #[test]
    fn given_truncated_merge_when_reported_then_any_truncated_is_set_until_reseeded() {
        let mut graph = ExploreGraph::default();
        let mut cut = fan("hub", "n", "Node", 2);
        cut.truncated = true;

        graph.seed(&cut);
        assert!(graph.any_truncated());
        graph.seed(&fan("other", "m", "Node", 2));
        assert!(!graph.any_truncated());
    }

    #[test]
    fn given_fan_of_neighbours_when_legend_built_then_counts_sort_by_count_then_name() {
        let graph = {
            let mut graph = ExploreGraph::default();
            graph.seed(&fan("hub", "n", "Node", 3));
            graph
        };

        let legend = graph.legend();

        assert_eq!(
            legend.kinds.first().map(|row| row.name.as_str()),
            Some("Node")
        );
        assert_eq!(legend.kinds.first().map(|row| row.count), Some(3));
        assert_eq!(legend.relations.first().map(|row| row.count), Some(3));
    }
}
