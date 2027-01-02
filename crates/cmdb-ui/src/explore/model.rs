use std::collections::{BTreeMap, BTreeSet};

use crate::data::Graph;
pub use crate::data::GroupTotal;

const TRAIL_CAP: usize = 32;
const FIND_CAP: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hood {
    pub root: String,
    pub nodes: Vec<HoodNode>,
    pub edges: Vec<HoodEdge>,
    pub totals: Vec<GroupTotal>,
    pub totals_partial: bool,
    pub truncated: bool,
    pub postgres_fallback: bool,
    pub tags_truncated: bool,
}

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
    #[must_use]
    pub fn from_loaded(graph: &Graph) -> Option<Self> {
        Some(Self::for_root(graph, graph.tag_root.as_deref()?))
    }

    pub(super) fn for_root(graph: &Graph, root: &str) -> Self {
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
        Self {
            root: root.to_owned(),
            nodes,
            edges,
            totals: graph.group_totals.clone(),
            totals_partial: graph.group_totals_partial,
            truncated: graph.truncated,
            postgres_fallback: graph.postgres_fallback,
            tags_truncated: graph.tags_truncated,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merge {
    pub added_nodes: usize,
    pub added_edges: usize,
    pub folded: usize,
    pub limit_reached: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Node {
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) aws_id: String,
    pub(super) seen_from: BTreeSet<String>,
    pub(super) stack: Option<String>,
    pub(super) groups: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stack {
    pub(super) kind: String,
    pub(super) members: Vec<String>,
    pub(super) root: String,
    pub(super) relation: String,
    pub(super) outgoing: bool,
    pub(super) total: Option<usize>,
    pub(super) loaded: usize,
    pub(super) partial: bool,
}

pub(super) fn remaining(stack: &Stack, visible: usize) -> usize {
    match stack.total {
        Some(total) => total.saturating_sub(visible),
        None => stack.members.len(),
    }
}

pub(super) fn short_kind(kind: &str) -> String {
    let mut friendly = String::new();
    crate::naming::write_friendly_kind(kind, &mut friendly);
    friendly
        .rsplit(" · ")
        .next()
        .map_or_else(String::new, str::to_owned)
}

#[must_use]
pub fn stack_label(stack: &Stack, visible: usize) -> String {
    let total = stack.total.unwrap_or_else(|| visible.max(stack.members.len()));
    let hidden = total.saturating_sub(visible);
    let plus = if stack.partial { "+" } else { "" };
    let arrow = if stack.outgoing { "→" } else { "←" };
    format!(
        "{arrow} {relation} · {total}{plus} · {kind} · {hidden} hidden",
        relation = stack.relation,
        kind = short_kind(&stack.kind),
    )
}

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
    pub(super) truncated: bool,
    pub(super) query_truncated: bool,
    pub(super) postgres_fallback: bool,
    pub(super) tags_truncated: bool,
    pub(super) at_limit: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub nodes: Vec<ViewNode>,
    pub edges: Vec<ViewEdge>,
    pub truncated: bool,
    pub postgres_fallback: bool,
    pub tags_truncated: bool,
}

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
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.nodes
            .values()
            .filter(|node| node.stack.is_none())
            .count()
            .saturating_add(self.stacks.len())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.node_count() == 0
    }

    #[must_use]
    pub fn any_truncated(&self) -> bool {
        self.truncated || self.query_truncated
    }

    pub(super) fn merge_coverage(&mut self, hood: &Hood) {
        self.query_truncated |= hood.truncated;
        self.postgres_fallback |= hood.postgres_fallback;
        self.tags_truncated |= hood.tags_truncated;
    }

    #[must_use]
    pub fn at_limit(&self) -> bool {
        self.at_limit
    }

    pub(super) fn stored(&self, id: &str) -> bool {
        self.nodes.contains_key(id) || self.stacks.contains_key(id)
    }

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

    fn name_of(&self, id: &str) -> &str {
        self.nodes.get(id).map_or("", |node| node.name.as_str())
    }

    #[must_use]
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
                    let shown = visible.get(id.as_str()).copied().unwrap_or(0);
                    let count = remaining(stack, shown);
                    ViewNode {
                        id: id.clone(),
                        name: stack_label(stack, shown),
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
        View {
            nodes,
            edges,
            truncated: self.query_truncated,
            postgres_fallback: self.postgres_fallback,
            tags_truncated: self.tags_truncated,
        }
    }

    #[must_use]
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

    #[must_use]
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

    #[must_use]
    pub fn neighbours(&self, id: &str) -> Vec<NeighbourGroup> {
        let mut groups: BTreeMap<(String, bool, String), Vec<String>> = BTreeMap::new();
        for edge in &self.edges {
            let Some((other, outgoing)) = neighbour(edge, id) else {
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
            .map(|(key, members)| self.neighbour_group(key, members))
            .collect()
    }

    fn neighbour_group(
        &self,
        (relation, outgoing, kind): (String, bool, String),
        mut members: Vec<String>,
    ) -> NeighbourGroup {
        members.sort_by(|a, b| self.name_of(a).cmp(self.name_of(b)).then_with(|| a.cmp(b)));
        members.dedup();
        NeighbourGroup {
            relation,
            outgoing,
            kind,
            members,
        }
    }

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

    pub fn visit(&mut self, id: &str) {
        if self.trail.last().map(String::as_str) == Some(id) {
            return;
        }
        self.trail.push(id.to_owned());
        if self.trail.len() > TRAIL_CAP {
            self.trail.remove(0);
        }
    }

    #[must_use]
    pub fn trail(&self) -> &[String] {
        &self.trail
    }

    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.stored(id)
    }

    #[must_use]
    pub fn root(&self) -> Option<&str> {
        self.root.as_deref()
    }

    #[must_use]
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

fn neighbour<'a>(edge: &'a HoodEdge, id: &'a str) -> Option<(&'a str, bool)> {
    if edge.from == id {
        return Some((edge.to.as_str(), true));
    }
    if edge.to == id {
        return Some((edge.from.as_str(), false));
    }
    None
}

fn tally<'a>(names: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, usize> {
    let mut counts = BTreeMap::new();
    for name in names {
        let count: &mut usize = counts.entry(name).or_default();
        *count = count.saturating_add(1);
    }
    counts
}

fn ranked(mut rows: Vec<LegendRow>) -> Vec<LegendRow> {
    rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    rows
}

#[must_use]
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
            postgres_fallback: true,
            tags_truncated: true,
            ..Graph::default()
        };

        let hood = Hood::from_loaded(&graph).ok_or("loaded graph names no root")?;

        assert_eq!(hood.root, "k1");
        assert!(hood.truncated);
        assert!(hood.postgres_fallback);
        assert!(hood.tags_truncated);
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
