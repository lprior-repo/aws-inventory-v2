use std::collections::{BTreeMap, BTreeSet};

use super::budget::{MAX_HELD, admit};
use super::model::{ExploreGraph, Node, Stack, remaining, visible_counts};
use super::{
    FOLD_KEEP, FOLD_OVER, Hood, HoodEdge, HoodNode, MAX_NODES, Merge, UNFOLD_STEP, WIDE_FOLD_OVER,
    WIDE_GROUPS, WIDE_KEEP,
};

fn stack_id(root: &str, relation: &str, outgoing: bool, kind: &str) -> String {
    let direction = if outgoing { "out" } else { "in" };
    format!("stack:{root}:{relation}:{direction}:{kind}")
}

type GroupKey = (String, bool, String);

fn neighbour<'a>(edge: &'a HoodEdge, root: &str) -> Option<(&'a str, bool)> {
    let (other, outgoing) = if edge.from == root {
        (edge.to.as_str(), true)
    } else if edge.to == root {
        (edge.from.as_str(), false)
    } else {
        return None;
    };
    (other != root).then_some((other, outgoing))
}
struct Group<'a> {
    source: String,
    members: Vec<&'a HoodNode>,
}

struct MergeContext<'a> {
    hood: &'a Hood,
    root: &'a str,
    loaded: &'a BTreeMap<GroupKey, usize>,
    keep_each: usize,
    over: usize,
    result: Merge,
    budget: usize,
    held_room: usize,
}

struct Neighbourhood<'a> {
    kinds: BTreeMap<&'a str, &'a HoodNode>,
    groups: BTreeMap<GroupKey, Group<'a>>,
    loaded: BTreeMap<GroupKey, usize>,
    direct: Vec<&'a HoodNode>,
    wide: bool,
}

struct Admission<'a> {
    root: &'a str,
    stack: Option<String>,
    group: Option<String>,
}

fn cluster_edges<'a>(
    hood: &'a Hood,
    root: &str,
    fresh: &BTreeMap<&str, &'a HoodNode>,
    kinds: &BTreeMap<&str, &'a HoodNode>,
) -> (BTreeMap<GroupKey, Group<'a>>, BTreeMap<GroupKey, usize>) {
    let mut groups: BTreeMap<GroupKey, Group<'a>> = BTreeMap::new();
    let mut loaded: BTreeMap<GroupKey, usize> = BTreeMap::new();
    let mut counted: BTreeSet<(GroupKey, &str)> = BTreeSet::new();
    let mut assigned: BTreeSet<&str> = BTreeSet::new();
    for edge in &hood.edges {
        let Some((other, outgoing)) = neighbour(edge, root) else {
            continue;
        };
        let Some(&node) = kinds.get(other) else {
            continue;
        };
        let key: GroupKey = (edge.relation.clone(), outgoing, node.kind.clone());
        if counted.insert((key.clone(), other)) {
            let count = loaded.entry(key.clone()).or_insert(0);
            *count = count.saturating_add(1);
        }
        let group = groups.entry(key).or_insert_with(|| Group {
            source: edge.source.clone(),
            members: Vec::new(),
        });
        if let Some(&fresh_node) = fresh.get(other)
            && assigned.insert(other)
        {
            group.members.push(fresh_node);
        }
    }
    (groups, loaded)
}

fn member_ids<'a>(groups: &BTreeMap<GroupKey, Group<'a>>) -> BTreeSet<&'a str> {
    groups
        .values()
        .flat_map(|group| group.members.iter().map(|node| node.id.as_str()))
        .collect()
}

fn group_total(hood: &Hood, relation: &str, outgoing: bool, kind: &str) -> Option<usize> {
    hood.totals
        .iter()
        .find(|t| t.relation == relation && t.outgoing == outgoing && t.kind == kind)
        .map(|t| t.total)
}

fn needs_stack(
    ctx: &MergeContext<'_>,
    members: &[&HoodNode],
    existing: bool,
    total: Option<usize>,
    held: usize,
) -> bool {
    let folds = existing || members.len() > ctx.over || total.is_some_and(|t| t > held);
    let admitted = members.len().min(ctx.held_room);
    let visible_room = ctx.keep_each.min(ctx.budget.saturating_sub(1));
    folds && (existing || total.is_some() || admitted > visible_room)
}

fn wide_groups(hood: &Hood, groups: &BTreeMap<GroupKey, Group<'_>>) -> bool {
    let count = if hood.totals.is_empty() {
        groups
            .values()
            .filter(|group| !group.members.is_empty())
            .count()
    } else {
        hood.totals.len()
    };
    count > WIDE_GROUPS
}

impl ExploreGraph {
    pub fn seed(&mut self, hood: &Hood) {
        self.nodes.clear();
        self.stacks.clear();
        self.edges.clear();
        self.expanded.clear();
        self.pinned.clear();
        self.trail.clear();
        self.truncated = false;
        self.query_truncated = false;
        self.postgres_fallback = false;
        self.tags_truncated = false;
        self.at_limit = false;
        self.root = Some(hood.root.clone());
        self.merge(hood);
        self.trail.push(hood.root.clone());
    }

    pub fn merge(&mut self, hood: &Hood) -> Merge {
        let root = hood.root.as_str();
        let mut result = Merge::default();
        let held_room = self.begin_merge(hood, &mut result);
        self.promote_folded(hood, &mut result);
        self.mark_seen(hood);
        let Neighbourhood {
            kinds,
            groups,
            loaded,
            direct,
            wide,
        } = self.neighbourhood(hood, root);
        let mut ctx = MergeContext {
            hood,
            root,
            loaded: &loaded,
            keep_each: if wide { WIDE_KEEP } else { FOLD_KEEP },
            over: if wide { WIDE_FOLD_OVER } else { FOLD_OVER },
            result,
            budget: MAX_NODES.saturating_sub(self.node_count()),
            held_room,
        };
        for node in direct {
            if !self.admit_within_budget(&mut ctx, node, None) {
                break;
            }
        }
        for (key, mut group) in groups {
            self.merge_group(&mut ctx, &key, &mut group);
        }
        let mut result = ctx.result;
        self.tag_groups(hood, root, &kinds);
        self.link_edges(hood, &mut result);
        result
    }

    fn begin_merge(&mut self, hood: &Hood, result: &mut Merge) -> usize {
        let incoming = self.unheld(&hood.nodes);
        let held_room = admit(self.nodes.len(), incoming, MAX_HELD);
        if held_room < incoming {
            result.limit_reached = true;
            self.truncated = true;
        }
        self.merge_coverage(hood);
        self.expanded.insert(hood.root.clone());
        self.release(&hood.root);
        held_room
    }

    fn promote_folded(&mut self, hood: &Hood, result: &mut Merge) {
        let mut room = MAX_NODES.saturating_sub(self.node_count());
        let mut promoted = false;
        for node in &hood.nodes {
            let folded = self
                .nodes
                .get(&node.id)
                .is_some_and(|stored| stored.stack.is_some());
            if !folded {
                continue;
            }
            if room == 0 {
                result.limit_reached = true;
                continue;
            }
            self.detach(&node.id);
            room = room.saturating_sub(1);
            promoted = true;
        }
        if promoted {
            self.tidy();
        }
    }

    fn mark_seen(&mut self, hood: &Hood) {
        for node in &hood.nodes {
            if let Some(stored) = self.nodes.get_mut(&node.id) {
                stored.seen_from.insert(hood.root.clone());
            }
        }
    }

    fn neighbourhood<'a>(&self, hood: &'a Hood, root: &str) -> Neighbourhood<'a> {
        let kinds: BTreeMap<&'a str, &'a HoodNode> = hood
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        let fresh = self.fresh_nodes(hood, root);
        let (groups, loaded) = cluster_edges(hood, root, &fresh, &kinds);
        let assigned = member_ids(&groups);
        let wide = wide_groups(hood, &groups);
        Neighbourhood {
            kinds,
            groups,
            loaded,
            direct: self.direct_nodes(hood, &assigned),
            wide,
        }
    }

    fn fresh_nodes<'a>(&self, hood: &'a Hood, root: &str) -> BTreeMap<&'a str, &'a HoodNode> {
        hood.nodes
            .iter()
            .filter(|node| node.id.as_str() != root && !self.nodes.contains_key(&node.id))
            .map(|node| (node.id.as_str(), node))
            .collect()
    }

    fn direct_nodes<'a>(&self, hood: &'a Hood, assigned: &BTreeSet<&str>) -> Vec<&'a HoodNode> {
        let mut direct = Vec::new();
        let mut listed: BTreeSet<&str> = BTreeSet::new();
        for node in &hood.nodes {
            let id = node.id.as_str();
            if !self.nodes.contains_key(id) && !assigned.contains(id) && listed.insert(id) {
                direct.push(node);
            }
        }
        direct
    }

    fn tag_groups(&mut self, hood: &Hood, root: &str, kinds: &BTreeMap<&str, &HoodNode>) {
        for edge in &hood.edges {
            let Some((other, outgoing)) = neighbour(edge, root) else {
                continue;
            };
            let Some(node) = kinds.get(other) else {
                continue;
            };
            if let Some(stored) = self.nodes.get_mut(other) {
                stored
                    .groups
                    .insert(stack_id(root, &edge.relation, outgoing, &node.kind));
            }
        }
    }

    fn link_edges(&mut self, hood: &Hood, result: &mut Merge) {
        for edge in &hood.edges {
            if self.stored(&edge.from) && self.stored(&edge.to) && self.edges.insert(edge.clone()) {
                result.added_edges = result.added_edges.saturating_add(1);
            }
        }
    }

    fn admit_within_budget(
        &mut self,
        ctx: &mut MergeContext<'_>,
        node: &HoodNode,
        group: Option<String>,
    ) -> bool {
        if ctx.budget == 0 {
            ctx.result.limit_reached = true;
            return false;
        }
        if ctx.held_room == 0 {
            ctx.result.limit_reached = true;
            self.truncated = true;
            return false;
        }
        self.admit_fresh(
            node,
            &Admission {
                root: ctx.root,
                stack: None,
                group,
            },
            &mut ctx.held_room,
        );
        ctx.budget = ctx.budget.saturating_sub(1);
        ctx.result.added_nodes = ctx.result.added_nodes.saturating_add(1);
        true
    }

    fn merge_group(&mut self, ctx: &mut MergeContext<'_>, key: &GroupKey, group: &mut Group<'_>) {
        let (relation, outgoing, kind) = key.clone();
        let mut members = std::mem::take(&mut group.members);
        members.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        let id = stack_id(ctx.root, &relation, outgoing, &kind);
        let total = group_total(ctx.hood, &relation, outgoing, &kind);
        let held = ctx.loaded.get(key).copied().unwrap_or(0);
        let existing = self.stacks.contains_key(&id);
        if !needs_stack(ctx, &members, existing, total, held) {
            self.admit_group_members(ctx, &id, &members);
            return;
        }
        if !self.reserve_stack(ctx, existing) {
            return;
        }
        if !existing {
            self.create_stack(ctx, &id, relation, outgoing, kind, group);
        }
        let keep = if existing {
            0
        } else {
            ctx.keep_each.min(members.len())
        };
        let folded_ids = self.fold_members(ctx, &id, keep, &members);
        self.update_stack(ctx, &id, total, held, &folded_ids);
        ctx.result.added_nodes = ctx.result.added_nodes.saturating_add(members.len());
    }

    fn reserve_stack(&mut self, ctx: &mut MergeContext<'_>, existing: bool) -> bool {
        let reserve = usize::from(!existing);
        if ctx.budget < reserve {
            ctx.result.limit_reached = true;
            return false;
        }
        ctx.budget = ctx.budget.saturating_sub(reserve);
        true
    }

    fn create_stack(
        &mut self,
        ctx: &mut MergeContext<'_>,
        id: &str,
        relation: String,
        outgoing: bool,
        kind: String,
        group: &mut Group<'_>,
    ) {
        self.stacks.insert(
            id.to_owned(),
            Stack {
                kind,
                members: Vec::new(),
                root: ctx.root.to_owned(),
                relation: relation.clone(),
                outgoing,
                total: None,
                loaded: 0,
                partial: false,
            },
        );
        let (from, to) = if outgoing {
            (ctx.root.to_owned(), id.to_owned())
        } else {
            (id.to_owned(), ctx.root.to_owned())
        };
        if self.edges.insert(HoodEdge {
            from,
            to,
            relation,
            source: std::mem::take(&mut group.source),
        }) {
            ctx.result.added_edges = ctx.result.added_edges.saturating_add(1);
        }
    }

    fn update_stack(
        &mut self,
        ctx: &mut MergeContext<'_>,
        id: &str,
        total: Option<usize>,
        held: usize,
        folded_ids: &[String],
    ) {
        if let Some(stack) = self.stacks.get_mut(id) {
            stack.members.extend(folded_ids.iter().cloned());
            stack.total = total.or(stack.total);
            stack.partial = total.is_some() && ctx.hood.totals_partial;
            stack.loaded = stack.loaded.max(held);
        }
        ctx.result.folded = ctx.result.folded.saturating_add(folded_ids.len());
    }

    fn admit_group_members(&mut self, ctx: &mut MergeContext<'_>, id: &str, members: &[&HoodNode]) {
        for node in members {
            if !self.admit_within_budget(ctx, node, Some(id.to_owned())) {
                break;
            }
        }
    }

    fn fold_members(
        &mut self,
        ctx: &mut MergeContext<'_>,
        id: &str,
        keep: usize,
        members: &[&HoodNode],
    ) -> Vec<String> {
        let mut folded_ids = Vec::new();
        for (index, node) in members.iter().enumerate() {
            if index < keep && ctx.budget > 0 && ctx.held_room > 0 {
                self.admit_fresh(
                    node,
                    &Admission {
                        root: ctx.root,
                        stack: None,
                        group: Some(id.to_owned()),
                    },
                    &mut ctx.held_room,
                );
                ctx.budget = ctx.budget.saturating_sub(1);
                continue;
            }
            if index < keep {
                ctx.result.limit_reached = true;
            }
            if ctx.held_room > 0 {
                self.admit_fresh(
                    node,
                    &Admission {
                        root: ctx.root,
                        stack: Some(id.to_owned()),
                        group: Some(id.to_owned()),
                    },
                    &mut ctx.held_room,
                );
                folded_ids.push(node.id.clone());
            } else {
                ctx.result.limit_reached = true;
                self.truncated = true;
            }
        }
        folded_ids
    }

    pub fn unfold(&mut self, stack_id: &str) -> usize {
        self.at_limit = false;
        let room = MAX_NODES.saturating_sub(self.node_count());
        let Some(stack) = self.stacks.get_mut(stack_id) else {
            return 0;
        };
        let wanted = stack.members.len().min(UNFOLD_STEP);
        let take = wanted.min(room);
        self.at_limit = take < wanted;
        let moved: Vec<String> = stack.members.drain(..take).collect();
        for member in &moved {
            if let Some(node) = self.nodes.get_mut(member) {
                node.stack = None;
            }
        }
        self.tidy();
        moved.len()
    }

    pub fn collapse(&mut self, id: &str) -> usize {
        self.expanded.remove(id);
        for node in self.nodes.values_mut() {
            node.seen_from.remove(id);
        }
        self.drop_stacks_of(id);
        let focus = self.trail.last().cloned();
        let mut removed = 0_usize;
        let budget = self.nodes.len();
        for _ in 0..budget {
            let orphans: Vec<String> = self
                .nodes
                .iter()
                .filter(|(node_id, node)| {
                    node_id.as_str() != id
                        && !self.live(node)
                        && !self.protected(node_id.as_str(), focus.as_deref())
                })
                .map(|(node_id, _)| node_id.clone())
                .collect();
            if orphans.is_empty() {
                break;
            }
            for node_id in &orphans {
                self.nodes.remove(node_id);
            }
            removed = removed.saturating_add(orphans.len());
            self.tidy();
        }
        removed
    }

    fn drop_stacks_of(&mut self, root: &str) {
        let gone: BTreeSet<String> = self
            .stacks
            .iter()
            .filter(|(_, stack)| stack.root == root)
            .map(|(id, _)| id.clone())
            .collect();
        if gone.is_empty() {
            return;
        }
        for node in self.nodes.values_mut() {
            if node
                .stack
                .as_ref()
                .is_some_and(|stack| gone.contains(stack))
            {
                node.stack = None;
            }
        }
        self.stacks.retain(|id, _| !gone.contains(id));
        self.tidy();
    }
    fn live(&self, node: &Node) -> bool {
        node.seen_from.iter().any(|id| self.expanded.contains(id))
    }

    fn protected(&self, id: &str, focus: Option<&str>) -> bool {
        self.root.as_deref() == Some(id)
            || self.pinned.contains(id)
            || self.expanded.contains(id)
            || focus == Some(id)
    }

    pub(super) fn admit(
        &mut self,
        node: &HoodNode,
        root: &str,
        stack: Option<String>,
        group: Option<String>,
    ) {
        self.nodes.insert(
            node.id.clone(),
            Node {
                name: node.name.clone(),
                kind: node.kind.clone(),
                aws_id: node.aws_id.clone(),
                seen_from: BTreeSet::from([root.to_owned()]),
                stack,
                groups: group.into_iter().collect(),
            },
        );
    }

    fn admit_fresh(&mut self, node: &HoodNode, state: &Admission<'_>, held_room: &mut usize) {
        self.admit(node, state.root, state.stack.clone(), state.group.clone());
        *held_room = held_room.saturating_sub(1);
    }

    fn detach(&mut self, id: &str) {
        let Some(stack_id) = self.nodes.get_mut(id).and_then(|node| node.stack.take()) else {
            return;
        };
        if let Some(stack) = self.stacks.get_mut(&stack_id) {
            stack.members.retain(|member| member.as_str() != id);
        }
    }

    fn release(&mut self, id: &str) {
        self.detach(id);
        self.tidy();
    }

    fn tidy(&mut self) {
        let nodes = &self.nodes;
        for (id, stack) in &mut self.stacks {
            stack.members.retain(|member| {
                nodes
                    .get(member)
                    .is_some_and(|node| node.stack.as_deref() == Some(id.as_str()))
            });
        }
        let visible = visible_counts(nodes);
        self.stacks.retain(|id, stack| {
            !stack.members.is_empty()
                || remaining(stack, visible.get(id.as_str()).copied().unwrap_or(0)) > 0
        });
        let stacks = &self.stacks;
        self.edges.retain(|edge| {
            [&edge.from, &edge.to]
                .into_iter()
                .all(|id| nodes.contains_key(id) || stacks.contains_key(id))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::GroupTotal;
    use crate::explore::history::back_index;
    use crate::explore::support::{fan, link, neighbourhood, node};

    const HUB_STACK: &str = "stack:hub:uses:out:Node";

    fn seeded(hood: &Hood) -> ExploreGraph {
        let mut graph = ExploreGraph::default();
        graph.seed(hood);
        graph
    }

    fn view_ids(graph: &ExploreGraph) -> Vec<String> {
        graph
            .visible()
            .nodes
            .into_iter()
            .map(|node| node.id)
            .collect()
    }

    struct Lcg(u64);

    impl Lcg {
        fn below(&mut self, bound: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(self.0 >> 33).unwrap_or(0) % bound.max(1)
        }

        fn chance(&mut self, percent: usize) -> bool {
            self.below(100) < percent
        }
    }

    const POOL: usize = 30;

    fn pool_id(index: usize) -> String {
        format!("p{index:03}")
    }

    fn pool_kind(index: usize) -> &'static str {
        if index % 3 == 0 { "Db" } else { "Node" }
    }

    fn random_hood(rng: &mut Lcg) -> Hood {
        let root = rng.below(POOL);
        let mut nodes = vec![node(&pool_id(root), pool_kind(root))];
        let mut edges = Vec::new();
        for index in 0..POOL {
            if index == root || !rng.chance(60) {
                continue;
            }
            nodes.push(node(&pool_id(index), pool_kind(index)));
            let relation = if rng.chance(70) { "uses" } else { "reads" };
            if rng.chance(50) {
                edges.push(link(&pool_id(root), &pool_id(index), relation));
            } else {
                edges.push(link(&pool_id(index), &pool_id(root), relation));
            }
        }
        for _ in 0..3 {
            if let (Some(from), Some(to)) = (
                nodes.get(rng.below(nodes.len())),
                nodes.get(rng.below(nodes.len())),
            ) {
                edges.push(link(&from.id, &to.id, "uses"));
            }
        }
        neighbourhood(&pool_id(root), nodes, edges)
    }

    fn assert_consistent(graph: &ExploreGraph) {
        let view = graph.visible();
        let drawn: BTreeSet<&str> = view.nodes.iter().map(|node| node.id.as_str()).collect();
        assert_eq!(drawn.len(), view.nodes.len(), "a node id is drawn twice");
        for edge in &view.edges {
            assert!(
                drawn.contains(edge.from.as_str()) && drawn.contains(edge.to.as_str()),
                "edge {edge:?} has an undrawn endpoint"
            );
        }
        for stack in graph.stacks.values() {
            for member in &stack.members {
                assert!(
                    !drawn.contains(member.as_str()),
                    "folded member {member} is also drawn"
                );
            }
        }
        assert!(graph.node_count() <= MAX_NODES);
    }

    #[test]
    fn given_seeded_root_when_inspected_then_expanded_and_first_on_trail()
    -> Result<(), Box<dyn std::error::Error>> {
        let graph = seeded(&fan("root", "a", "Svc", 2));

        let root = graph
            .visible()
            .nodes
            .into_iter()
            .find(|node| node.id == "root")
            .ok_or("root not drawn")?;
        assert!(root.expanded);
        assert_eq!(graph.trail(), ["root".to_owned()]);
        Ok(())
    }

    #[test]
    fn given_same_hood_twice_when_merged_then_second_merge_adds_nothing() {
        let hood = fan("root", "a", "Svc", 3);
        let mut graph = seeded(&hood);
        let before = graph.visible();

        let merge = graph.merge(&hood);

        assert_eq!(merge, Merge::default());
        assert_eq!(graph.visible(), before);
    }

    #[test]
    fn given_two_hoods_sharing_a_neighbour_when_merged_then_one_node_and_both_edges() {
        let mut graph = ExploreGraph::default();
        graph.seed(&neighbourhood(
            "a",
            vec![node("a", "Svc"), node("shared", "Db")],
            vec![link("a", "shared", "reads")],
        ));

        let merge = graph.merge(&neighbourhood(
            "b",
            vec![node("b", "Svc"), node("shared", "Db")],
            vec![link("b", "shared", "reads")],
        ));

        assert_eq!(merge.added_nodes, 1);
        assert_eq!(merge.added_edges, 1);
        assert_eq!(view_ids(&graph).len(), 3);
        assert_eq!(graph.visible().edges.len(), 2);
    }

    #[test]
    fn given_thirteen_same_kind_neighbours_when_merged_then_eight_shown_and_stack_of_five()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = ExploreGraph::default();

        let merge = graph.merge(&fan("hub", "n", "Node", 13));

        assert_eq!(merge.folded, 5);
        let view = graph.visible();
        assert_eq!(view.nodes.len(), 10);
        let stack = view
            .nodes
            .iter()
            .find(|node| node.id == HUB_STACK)
            .ok_or("stack not drawn")?;
        assert_eq!(stack.name, "→ uses · 13");
        assert_eq!(stack.stack, Some(5));
        Ok(())
    }

    #[test]
    fn given_twelve_same_kind_neighbours_when_merged_then_none_fold() {
        let mut graph = ExploreGraph::default();

        let merge = graph.merge(&fan("hub", "n", "Node", 12));

        assert_eq!(merge.folded, 0);
        assert_eq!(graph.visible().nodes.len(), 13);
    }

    #[test]
    fn given_hub_of_five_hundred_when_merged_then_folded_and_bounded()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = ExploreGraph::default();

        let merge = graph.merge(&fan("hub", "n", "Node", 500));

        assert_eq!(merge.folded, 492);
        assert!(!merge.limit_reached);

        assert_eq!(graph.node_count(), 10);
        let view = graph.visible();
        assert_eq!(view.nodes.len(), 10);
        let stack = view
            .nodes
            .iter()
            .find(|node| node.id == HUB_STACK)
            .ok_or("stack not drawn")?;
        assert_eq!(stack.stack, Some(492));
        Ok(())
    }

    #[test]
    fn given_hub_of_seven_hundred_when_merged_then_one_stack_holds_all_but_eight()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = ExploreGraph::default();

        let merge = graph.merge(&fan("hub", "n", "Node", 700));

        assert_eq!(merge.folded, 692);
        assert!(!merge.limit_reached);
        assert_eq!(graph.node_count(), 10);
        let view = graph.visible();
        assert_eq!(view.nodes.len(), 10);
        let stack = view
            .nodes
            .iter()
            .find(|node| node.id == HUB_STACK)
            .ok_or("stack not drawn")?;
        assert_eq!(stack.stack, Some(692));
        Ok(())
    }

    #[test]
    fn given_held_cap_nearly_full_when_merged_then_part_admitted_and_cut_reported() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "base", "Node", 3));

        let pad_to = MAX_HELD - 3;
        for index in 0..pad_to.saturating_sub(graph.held()) {
            graph.nodes.insert(
                format!("pad{index:05}"),
                Node {
                    name: format!("pad{index:05}"),
                    aws_id: format!("pad{index:05}"),
                    kind: "Pad".to_owned(),
                    seen_from: BTreeSet::from(["hub".to_owned()]),
                    stack: Some("stack:hub:uses:out:Pad".to_owned()),
                    groups: BTreeSet::new(),
                },
            );
        }
        assert_eq!(graph.held(), pad_to);

        let hood = fan("hub", "new", "Node", 20);
        let merge = graph.merge(&hood);

        assert!(merge.limit_reached, "the load exceeded the held room");
        assert!(graph.truncated, "partial admission must report truncation");
        assert_eq!(graph.held(), MAX_HELD, "partial admission fills the cap");
        assert!(
            graph.nodes.contains_key("new000"),
            "the room that existed must be used"
        );
        assert!(
            !graph.nodes.contains_key("new003"),
            "the remainder past the cap must not be stored"
        );
    }

    #[test]
    fn given_full_held_cap_when_merging_unknown_group_then_no_empty_stack() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", MAX_HELD - 1));
        assert_eq!(graph.held(), MAX_HELD);
        assert!(graph.visible().nodes.iter().any(|node| node.id == "n000"));

        let merge = graph.merge(&fan("n000", "x", "Other", 13));

        assert!(merge.limit_reached);
        assert!(graph.truncated);
        assert_eq!(graph.held(), MAX_HELD);
        let visible = graph.visible();
        let stack = "stack:n000:uses:out:Other";
        assert!(!visible.nodes.iter().any(|node| node.id == stack));
        assert!(
            !visible
                .edges
                .iter()
                .any(|edge| edge.from == stack || edge.to == stack)
        );
    }

    #[test]
    fn given_earlier_group_consumes_held_room_then_later_group_has_no_empty_stack() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", MAX_HELD - 2));
        let mut hood = fan("n000", "z", "Z", 13);
        hood.nodes.push(node("a", "A"));
        hood.edges.push(link("n000", "a", "uses"));

        let merge = graph.merge(&hood);

        assert!(merge.limit_reached);
        assert!(graph.truncated);
        assert_eq!(graph.held(), MAX_HELD);
        let visible = graph.visible();
        let stack = "stack:n000:uses:out:Z";
        assert!(visible.nodes.iter().any(|node| node.id == "a"));
        assert!(!visible.nodes.iter().any(|node| node.id == stack));
        assert!(
            !visible
                .edges
                .iter()
                .any(|edge| edge.from == stack || edge.to == stack)
        );
    }

    #[test]
    fn given_held_room_fits_only_visible_members_then_no_empty_stack() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", MAX_HELD - 2));

        let merge = graph.merge(&fan("n000", "z", "Z", 13));

        assert!(merge.limit_reached);
        assert!(graph.truncated);
        assert_eq!(graph.held(), MAX_HELD);
        let visible = graph.visible();
        let stack = "stack:n000:uses:out:Z";
        assert!(visible.nodes.iter().any(|node| node.id == "z000"));
        assert!(!visible.nodes.iter().any(|node| node.id == stack));
        assert!(
            !visible
                .edges
                .iter()
                .any(|edge| edge.from == stack || edge.to == stack)
        );
    }

    #[test]
    fn given_full_held_cap_when_group_total_is_known_then_placeholder_remains() {
        let mut graph = ExploreGraph::default();
        graph.seed(&fan("hub", "n", "Node", MAX_HELD - 1));

        let merge = graph.merge(&with_total(fan("n000", "z", "Db", 13), 13));

        assert!(merge.limit_reached);
        assert_eq!(graph.held(), MAX_HELD);
        let visible = graph.visible();
        let stack = "stack:n000:uses:out:Db";
        assert_eq!(
            visible
                .nodes
                .iter()
                .find(|node| node.id == stack)
                .and_then(|node| node.stack),
            Some(13)
        );
        assert!(
            visible
                .edges
                .iter()
                .any(|edge| edge.from == "n000" && edge.to == stack)
        );
    }

    #[test]
    fn given_stack_of_thirty_when_unfolded_then_twenty_four_move_and_stack_remains() {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("hub", "n", "Node", 38));

        let moved = graph.unfold(HUB_STACK);

        assert_eq!(moved, UNFOLD_STEP);
        assert!(!graph.at_limit());
        let view = graph.visible();
        assert_eq!(view.nodes.len(), 1 + 8 + 24 + 1);
        assert!(view.nodes.iter().any(|node| node.id == HUB_STACK));
    }

    #[test]
    fn given_stack_of_six_after_a_step_when_unfolded_then_stack_removed() {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("hub", "n", "Node", 38));
        graph.unfold(HUB_STACK);

        let moved = graph.unfold(HUB_STACK);

        assert_eq!(moved, 6);
        assert_eq!(graph.visible().nodes.len(), 39);
        assert!(view_ids(&graph).iter().all(|id| id != HUB_STACK));
    }

    #[test]
    fn given_stack_of_five_when_unfolded_then_stack_removed_and_all_shown() {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("hub", "n", "Node", 13));

        let moved = graph.unfold(HUB_STACK);

        assert_eq!(moved, 5);
        assert_eq!(graph.visible().nodes.len(), 14);
        assert!(view_ids(&graph).iter().all(|id| id != HUB_STACK));
    }

    #[test]
    fn given_full_budget_when_unfolded_then_nothing_moves_and_at_limit_is_set() {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("hub", "n", "Node", 38));
        let mut nodes = vec![node("hub", "Root")];
        let mut edges = Vec::new();
        for index in 0..590 {
            let id = format!("k{index:03}");
            edges.push(link("hub", &id, "uses"));
            nodes.push(node(&id, &format!("K{index:03}")));
        }
        graph.merge(&neighbourhood("hub", nodes, edges));
        assert_eq!(graph.node_count(), MAX_NODES);

        let moved = graph.unfold(HUB_STACK);

        assert_eq!(moved, 0);
        assert!(graph.at_limit());
        assert_eq!(graph.node_count(), MAX_NODES);
    }

    #[test]
    fn given_expansion_when_collapsed_then_only_nodes_it_introduced_go() {
        let mut graph = seeded(&neighbourhood(
            "root",
            vec![node("root", "Root"), node("a", "Svc"), node("b", "Svc")],
            vec![link("root", "a", "uses"), link("root", "b", "uses")],
        ));
        graph.merge(&neighbourhood(
            "a",
            vec![node("a", "Svc"), node("c", "Svc"), node("root", "Root")],
            vec![link("a", "c", "uses"), link("a", "root", "uses")],
        ));

        let removed = graph.collapse("a");

        assert_eq!(removed, 1);
        let ids = view_ids(&graph);
        assert!(ids.contains(&"a".to_owned()));
        assert!(ids.contains(&"b".to_owned()));
        assert!(!ids.contains(&"c".to_owned()));
    }

    #[test]
    fn given_chain_of_collapses_when_unrelated_collapse_runs_then_still_drawn_node_stays() {
        let mut graph = seeded(&neighbourhood(
            "root",
            vec![node("root", "Root"), node("a", "Svc")],
            vec![link("root", "a", "uses")],
        ));
        graph.merge(&neighbourhood(
            "a",
            vec![node("a", "Svc"), node("c", "Svc")],
            vec![link("a", "c", "uses")],
        ));
        graph.collapse("root");
        graph.collapse("a");
        graph.merge(&neighbourhood(
            "z",
            vec![node("z", "Root"), node("w", "Svc")],
            vec![link("z", "w", "uses")],
        ));

        assert!(view_ids(&graph).contains(&"a".to_owned()));

        let removed = graph.collapse("z");

        let ids = view_ids(&graph);
        assert_eq!(removed, 2);
        assert!(!ids.contains(&"a".to_owned()));
        assert!(!ids.contains(&"c".to_owned()));
        assert!(!ids.contains(&"w".to_owned()));
        assert!(ids.contains(&"root".to_owned()));
    }

    #[test]
    fn given_pinned_orphan_when_unrelated_collapse_runs_then_it_stays() {
        let mut graph = seeded(&neighbourhood(
            "root",
            vec![node("root", "Root"), node("a", "Svc")],
            vec![link("root", "a", "uses")],
        ));
        graph.merge(&neighbourhood(
            "a",
            vec![node("a", "Svc"), node("c", "Svc")],
            vec![link("a", "c", "uses")],
        ));
        graph.toggle_pin("c");
        graph.collapse("a");
        graph.merge(&neighbourhood(
            "z",
            vec![node("z", "Root"), node("w", "Svc")],
            vec![link("z", "w", "uses")],
        ));

        graph.collapse("z");

        let ids = view_ids(&graph);
        assert!(ids.contains(&"c".to_owned()));
        assert!(!ids.contains(&"w".to_owned()));
    }

    #[test]
    fn given_seed_when_every_expansion_collapses_then_seed_is_never_removed() {
        let mut graph = seeded(&neighbourhood(
            "root",
            vec![node("root", "Root"), node("a", "Svc")],
            vec![link("root", "a", "uses")],
        ));
        graph.merge(&neighbourhood(
            "a",
            vec![node("a", "Svc"), node("c", "Svc")],
            vec![link("a", "c", "uses")],
        ));

        graph.collapse("root");
        graph.collapse("a");
        graph.collapse("never-expanded");

        assert!(view_ids(&graph).contains(&"root".to_owned()));
    }

    #[test]
    fn given_pinned_node_when_collapsed_then_it_stays() {
        let mut graph = seeded(&neighbourhood(
            "root",
            vec![node("root", "Root"), node("a", "Svc")],
            vec![link("root", "a", "uses")],
        ));
        graph.merge(&neighbourhood(
            "a",
            vec![node("a", "Svc"), node("c", "Svc")],
            vec![link("a", "c", "uses")],
        ));
        graph.toggle_pin("c");

        let removed = graph.collapse("a");

        assert_eq!(removed, 0);
        assert!(view_ids(&graph).contains(&"c".to_owned()));
    }

    #[test]
    fn given_collapse_when_remerged_then_nodes_restored() -> Result<(), Box<dyn std::error::Error>>
    {
        let expansion = neighbourhood(
            "a",
            vec![node("a", "Svc"), node("c", "Svc")],
            vec![link("a", "c", "uses")],
        );
        let mut graph = seeded(&neighbourhood(
            "root",
            vec![node("root", "Root"), node("a", "Svc")],
            vec![link("root", "a", "uses")],
        ));
        graph.merge(&expansion);
        graph.collapse("a");

        let merge = graph.merge(&expansion);

        assert_eq!(merge.added_nodes, 1);
        assert_eq!(merge.added_edges, 1);
        let view = graph.visible();
        assert!(view.nodes.iter().any(|node| node.id == "c"));
        assert_eq!(view.edges.len(), 2);
        Ok(())
    }

    fn with_total(mut hood: Hood, total: usize) -> Hood {
        hood.totals = vec![GroupTotal {
            relation: "uses".to_owned(),
            outgoing: true,
            kind: "Db".to_owned(),
            total,
        }];
        hood
    }

    #[test]
    fn given_neighbours_all_held_when_total_is_larger_then_stack_pages_the_rest()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = ExploreGraph::default();
        graph.merge(&with_total(fan("a", "n", "Db", 24), 24));
        graph.unfold("stack:a:uses:out:Db");
        assert!(
            graph
                .visible()
                .nodes
                .iter()
                .all(|node| node.stack.is_none())
        );

        graph.merge(&with_total(fan("b", "n", "Db", 24), 30));

        let view = graph.visible();
        let stack = view
            .nodes
            .iter()
            .find(|node| node.id == "stack:b:uses:out:Db")
            .ok_or("stack not drawn")?;
        assert_eq!(stack.stack, Some(6));
        let page = graph
            .next_page("stack:b:uses:out:Db")
            .ok_or("no page for the rest")?;
        assert_eq!(page.offset, 24);
        Ok(())
    }

    #[test]
    fn given_shared_neighbour_when_group_unfolds_then_no_hidden_count_remains()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("a", "n", "Db", 1));
        let mut hood = with_total(fan("b", "m", "Db", 13), 14);
        hood.nodes.push(node("n000", "Db"));
        hood.edges.push(link("b", "n000", "uses"));
        graph.merge(&hood);
        let stack = graph
            .visible()
            .nodes
            .into_iter()
            .find(|node| node.id == "stack:b:uses:out:Db")
            .ok_or("stack not drawn")?;
        assert_eq!(stack.stack, Some(5));

        graph.unfold("stack:b:uses:out:Db");

        let view = graph.visible();
        assert_eq!(view.nodes.len(), 16);
        assert!(view.nodes.iter().all(|node| node.stack.is_none()));
        Ok(())
    }

    #[test]
    fn given_collapsed_root_with_folded_stack_then_stack_goes_and_reexpansion_restores_it() {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("hub", "n", "Node", 13));

        let removed = graph.collapse("hub");

        assert_eq!(removed, 13);
        let view = graph.visible();
        assert_eq!(view_ids(&graph), ["hub"]);
        assert!(view.edges.is_empty());

        let merge = graph.merge(&fan("hub", "n", "Node", 13));

        assert_eq!(merge.folded, 5);
        let stack = graph
            .visible()
            .nodes
            .into_iter()
            .find(|node| node.id == HUB_STACK);
        assert_eq!(stack.and_then(|node| node.stack), Some(5));
    }

    #[test]
    fn given_collapse_of_one_root_when_another_root_has_a_stack_then_that_stack_stays() {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("hub", "n", "Node", 13));
        graph.merge(&fan("other", "m", "Node", 13));

        graph.collapse("other");

        let stack = graph
            .visible()
            .nodes
            .into_iter()
            .find(|node| node.id == HUB_STACK);
        assert_eq!(stack.and_then(|node| node.stack), Some(5));
        assert!(
            graph
                .visible()
                .nodes
                .iter()
                .all(|node| !node.id.starts_with("stack:other:"))
        );
    }

    #[test]
    fn given_folded_neighbour_when_later_expansion_names_it_then_promoted_and_edge_drawn()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("hub", "n", "Node", 13));

        graph.merge(&neighbourhood(
            "other",
            vec![node("other", "Other"), node("n008", "Node")],
            vec![link("other", "n008", "uses")],
        ));

        let view = graph.visible();
        let promoted = view
            .nodes
            .iter()
            .find(|node| node.id == "n008")
            .ok_or("n008 not drawn")?;
        assert_eq!(promoted.stack, None);
        assert!(
            view.edges
                .iter()
                .any(|edge| edge.from == "other" && edge.to == "n008")
        );
        let stack = view
            .nodes
            .iter()
            .find(|node| node.id == HUB_STACK)
            .ok_or("stack not drawn")?;
        assert_eq!(stack.stack, Some(4));
        Ok(())
    }

    #[test]
    fn given_full_graph_when_merged_past_limit_then_limit_reached_and_nothing_added() {
        let wide: Vec<HoodNode> = (0..700)
            .map(|index| node(&format!("n{index:03}"), &format!("K{index:03}")))
            .collect();
        let edges: Vec<HoodEdge> = (0..700)
            .map(|index| link("root", &format!("n{index:03}"), "uses"))
            .collect();
        let mut nodes = vec![node("root", "Root")];
        nodes.extend(wide);
        let mut graph = ExploreGraph::default();

        let first = graph.merge(&neighbourhood("root", nodes, edges));
        let second = graph.merge(&neighbourhood(
            "other",
            vec![node("other", "Root"), node("extra", "Extra")],
            vec![link("other", "extra", "uses")],
        ));

        assert!(first.limit_reached);
        assert_eq!(graph.node_count(), MAX_NODES);
        assert!(second.limit_reached);
        assert_eq!(second.added_nodes, 0);
        assert_eq!(graph.node_count(), MAX_NODES);
    }

    #[test]
    fn given_self_edge_and_two_node_cycle_when_merged_then_each_edge_kept_once() {
        let mut graph = ExploreGraph::default();

        graph.merge(&neighbourhood(
            "a",
            vec![node("a", "Svc"), node("b", "Svc")],
            vec![
                link("a", "b", "uses"),
                link("b", "a", "uses"),
                link("a", "a", "self"),
                link("a", "b", "uses"),
            ],
        ));

        let view = graph.visible();
        assert_eq!(view.nodes.len(), 2);
        assert_eq!(view.edges.len(), 3);
    }

    #[test]
    fn given_folded_root_when_expanded_then_it_is_drawn_again()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = ExploreGraph::default();
        graph.merge(&fan("hub", "n", "Node", 13));
        graph.merge(&neighbourhood(
            "n012",
            vec![node("n012", "Node"), node("leaf", "Leaf")],
            vec![link("n012", "leaf", "uses")],
        ));

        let view = graph.visible();

        let folded = view
            .nodes
            .iter()
            .find(|node| node.id == "n012")
            .ok_or("expanded neighbour not drawn")?;
        assert!(folded.expanded);
        assert!(view.nodes.iter().any(|node| node.id == "leaf"));
        Ok(())
    }

    #[test]
    fn given_cap_nearly_full_when_hood_brings_only_held_nodes_then_root_is_expanded() {
        let mut graph = seeded(&fan("root", "a", "Svc", MAX_HELD - 2));
        assert_eq!(graph.held(), MAX_HELD - 1);

        let merge = graph.merge(&neighbourhood(
            "a000",
            vec![node("a000", "Svc"), node("root", "Root")],
            vec![link("root", "a000", "uses")],
        ));

        assert!(
            !merge.limit_reached,
            "a load adding no new node was refused"
        );
        assert!(graph.expanded.contains("a000"));
        assert_eq!(graph.held(), MAX_HELD - 1);
    }

    fn assert_no_stray_orphan(graph: &ExploreGraph, just: &str) {
        let focus = graph.trail.last().map(String::as_str);
        for (id, node) in &graph.nodes {
            assert!(
                id.as_str() == just || graph.live(node) || graph.protected(id, focus),
                "orphan {id} survived a collapse of {just}"
            );
        }
    }

    #[test]
    fn given_random_sequences_when_applied_then_visible_graph_stays_consistent() {
        let mut rng = Lcg(7);
        for _sequence in 0..200 {
            let mut graph = ExploreGraph::default();
            let mut history: Vec<String> = Vec::new();
            for _step in 0..40 {
                match rng.below(8) {
                    0 => {
                        graph.seed(&random_hood(&mut rng));
                        history.clear();
                    }
                    1 | 2 => {
                        graph.merge(&random_hood(&mut rng));
                    }
                    3 => {
                        let id = pool_id(rng.below(POOL));
                        graph.collapse(&id);
                        assert_no_stray_orphan(&graph, &id);
                    }
                    4 => {
                        let stacks: Vec<String> = graph.stacks.keys().cloned().collect();
                        if let Some(stack) = stacks.get(rng.below(stacks.len())) {
                            graph.unfold(stack);
                        }
                    }
                    5 => {
                        let id = pool_id(rng.below(POOL));
                        if rng.chance(50) {
                            graph.toggle_pin(&id);
                        } else {
                            graph.visit(&id);
                            history.push(id);
                        }
                    }
                    6 => {
                        let drawn: BTreeSet<String> = graph
                            .visible()
                            .nodes
                            .into_iter()
                            .map(|node| node.id)
                            .collect();
                        let flags: Vec<bool> =
                            history.iter().map(|id| drawn.contains(id)).collect();
                        if let Some(index) = back_index(&flags) {
                            let target = history.get(index).cloned().unwrap_or_default();
                            assert!(
                                drawn.contains(&target),
                                "Back selected an undrawn id {target}"
                            );
                            history.truncate(index);
                        }
                    }
                    _ => {
                        let hood = random_hood(&mut rng);
                        graph.seed(&hood);
                        history.clear();
                        assert!(history.is_empty());
                    }
                }
                assert!(graph.held() <= MAX_HELD, "held passed the cap");
                assert_consistent(&graph);
            }
        }
    }
}
