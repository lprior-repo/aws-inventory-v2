use std::collections::BTreeSet;

use super::budget::{MAX_HELD, admit};
use super::model::ExploreGraph;
use super::{Hood, HoodNode, Merge, PAGE_SIZE, PageRequest};

impl ExploreGraph {
    #[must_use]
    pub fn held(&self) -> usize {
        self.nodes.len()
    }

    pub(super) fn unheld(&self, nodes: &[HoodNode]) -> usize {
        nodes
            .iter()
            .filter(|node| !self.nodes.contains_key(&node.id))
            .map(|node| node.id.as_str())
            .collect::<BTreeSet<_>>()
            .len()
    }

    #[must_use]
    pub fn held_full(&self) -> bool {
        self.held() >= MAX_HELD
    }

    #[must_use]
    pub fn page_refused(&self, stack_id: &str) -> bool {
        let Some(stack) = self.stacks.get(stack_id) else {
            return false;
        };
        let more = stack.total.is_some_and(|total| stack.loaded < total);
        stack.members.is_empty() && more && self.held_full()
    }

    #[must_use]
    pub fn next_page(&self, stack_id: &str) -> Option<PageRequest> {
        let stack = self.stacks.get(stack_id)?;
        let total = stack.total?;
        if !stack.members.is_empty() || stack.loaded >= total || self.held_full() {
            return None;
        }
        Some(PageRequest {
            root: stack.root.clone(),
            relation: stack.relation.clone(),
            outgoing: stack.outgoing,
            kind: stack.kind.clone(),
            offset: stack.loaded,
            limit: PAGE_SIZE,
        })
    }

    pub fn absorb_page(&mut self, stack_id: &str, page: &Hood) -> Merge {
        let mut result = Merge::default();
        let Some(stack) = self.stacks.get(stack_id) else {
            return result;
        };
        let root = stack.root.clone();
        let kind = stack.kind.clone();
        self.merge_coverage(page);
        let incoming = self.unheld(&page.nodes);
        let room = admit(self.nodes.len(), incoming, MAX_HELD);
        if room < incoming {
            result.limit_reached = true;
            self.truncated = true;
        }
        let rows: Vec<_> = page
            .nodes
            .iter()
            .filter(|node| node.id != root && node.kind == kind)
            .collect();
        let exhausted = rows.is_empty();
        let mut consumed = 0_usize;
        let mut added = Vec::new();
        let mut held_room = room;
        for node in rows {
            if let Some(stored) = self.nodes.get_mut(&node.id) {
                stored.seen_from.insert(root.clone());
                stored.groups.insert(stack_id.to_owned());
                consumed = consumed.saturating_add(1);
                continue;
            }
            if held_room == 0 {
                result.limit_reached = true;
                self.truncated = true;
                break;
            }
            self.admit(
                node,
                &root,
                Some(stack_id.to_owned()),
                Some(stack_id.to_owned()),
            );
            held_room = held_room.saturating_sub(1);
            consumed = consumed.saturating_add(1);
            added.push(node.id.clone());
        }
        if let Some(present_stack) = self.stacks.get_mut(stack_id) {
            present_stack.members.extend(added.iter().cloned());
            present_stack.loaded = present_stack.loaded.saturating_add(consumed);
            if exhausted
                && !page.totals_partial
                && let Some(group_total) = page.totals.iter().find(|t| {
                    t.relation == present_stack.relation
                        && t.outgoing == present_stack.outgoing
                        && t.kind == present_stack.kind
                })
            {
                present_stack.total = Some(group_total.total);
                present_stack.partial = false;
            }
        }
        for edge in &page.edges {
            if self.stored(&edge.from) && self.stored(&edge.to) && self.edges.insert(edge.clone()) {
                result.added_edges = result.added_edges.saturating_add(1);
            }
        }
        result.folded = added.len();
        result.added_nodes = added.len();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::support::{link, neighbourhood, node};
    use crate::explore::{FOLD_OVER, GroupTotal, MAX_NODES, UNFOLD_STEP};

    fn paged_hood(total: Option<usize>, loaded: usize) -> Hood {
        let mut nodes = vec![node("root", "Root")];
        let mut edges = Vec::new();
        for index in 0..loaded {
            let id = format!("svc{index:03}");
            edges.push(link("root", &id, "uses"));
            nodes.push(node(&id, "Svc"));
        }
        let mut hood = neighbourhood("root", nodes, edges);
        if let Some(present_total) = total {
            hood.totals = vec![GroupTotal {
                relation: "uses".to_owned(),
                outgoing: true,
                kind: "Svc".to_owned(),
                total: present_total,
            }];
        }
        hood
    }

    fn stack_id() -> &'static str {
        "stack:root:uses:out:Svc"
    }

    fn stack_count(graph: &ExploreGraph) -> Option<usize> {
        graph
            .visible()
            .nodes
            .iter()
            .find(|node| node.id == stack_id())
            .and_then(|node| node.stack)
    }

    fn unfold_all(graph: &mut ExploreGraph) {
        while graph.unfold(stack_id()) > 0 {}
    }

    fn page(offset: usize, count: usize) -> Hood {
        let mut hood = paged_hood(None, 0);
        for index in offset..offset.saturating_add(count) {
            let id = format!("svc{index:03}");
            hood.edges.push(link("root", &id, "uses"));
            hood.nodes.push(node(&id, "Svc"));
        }
        hood
    }

    #[test]
    fn given_cap_nearly_full_when_page_repeats_the_held_root_then_all_new_members_land() {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(Some(MAX_HELD + 100), 9_993));
        assert_eq!(graph.held(), MAX_HELD - 6);

        let merge = graph.absorb_page(stack_id(), &page(9_993, 6));

        assert!(!merge.limit_reached, "a page that fits was refused");
        assert_eq!(merge.added_nodes, 6);
        assert_eq!(graph.held(), MAX_HELD);
    }

    #[test]
    fn given_cap_nearly_full_when_page_overflows_then_part_absorbed_and_cut_reported() {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(Some(MAX_HELD + 100), 9_995));
        assert_eq!(graph.held(), MAX_HELD - 4);

        let merge = graph.absorb_page(stack_id(), &page(9_995, 10));

        assert!(merge.limit_reached, "the page exceeded the held room");
        assert!(graph.truncated, "partial absorption must report truncation");
        assert_eq!(merge.added_nodes, 4, "only the room left is absorbed");
        assert_eq!(graph.held(), MAX_HELD, "partial absorption fills the cap");
        assert!(
            graph.nodes.contains_key("svc9995"),
            "the room that existed must be used"
        );
        assert!(
            !graph.nodes.contains_key("svc9999"),
            "the remainder past the cap must not be stored"
        );
    }

    #[test]
    fn given_true_total_when_stack_counted_then_count_is_total_minus_visible() {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(Some(30), 30));

        assert_eq!(stack_count(&graph), Some(22));
    }

    #[test]
    fn given_five_groups_when_folded_then_three_stay_visible_per_group() {
        let mut nodes = vec![node("root", "Root")];
        let mut edges = Vec::new();
        let mut totals = Vec::new();
        for group in 0..5 {
            let kind = format!("Kind{group}");
            for index in 0..13 {
                let id = format!("g{group}-{index:02}");
                edges.push(link("root", &id, "uses"));
                nodes.push(node(&id, &kind));
            }
            totals.push(GroupTotal {
                relation: "uses".to_owned(),
                outgoing: true,
                kind,
                total: 13,
            });
        }
        let mut hood = neighbourhood("root", nodes, edges);
        hood.totals = totals;
        let mut graph = ExploreGraph::default();
        graph.seed(&hood);
        let view = graph.visible();
        let stacks: Vec<_> = view
            .nodes
            .iter()
            .filter(|node| node.stack.is_some())
            .collect();
        assert_eq!(stacks.len(), 5);
        assert!(stacks.iter().all(|node| node.stack == Some(10)));
        let shown = view
            .nodes
            .iter()
            .filter(|node| node.stack.is_none())
            .count();
        assert_eq!(shown, 1 + 5 * 3, "root plus three visible per group");
    }

    #[test]
    fn given_partial_load_when_pages_arrive_then_offset_advances_and_ends_at_total() {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(Some(30), 24));
        assert!(
            graph.next_page(stack_id()).is_none(),
            "members still folded"
        );
        unfold_all(&mut graph);
        let first = graph
            .next_page(stack_id())
            .expect("page past the loaded 24");
        assert_eq!(first.offset, 24);
        assert_eq!(first.limit, PAGE_SIZE);
        let mut next = page(24, 6);
        next.postgres_fallback = true;
        next.truncated = true;
        next.tags_truncated = true;
        graph.absorb_page(stack_id(), &next);
        assert!(graph.next_page(stack_id()).is_none(), "total reached");
        assert_eq!(
            stack_count(&graph),
            Some(6),
            "the six absorbed members stay hidden"
        );
        unfold_all(&mut graph);
        assert_eq!(stack_count(&graph), None, "the stack goes once it is empty");
        let (drawn, _) = crate::explore::canvas::drawn(&graph.visible());
        assert!(drawn.postgres_fallback && drawn.truncated && drawn.tags_truncated);
    }

    #[test]
    fn given_shared_page_member_when_other_root_collapses_then_member_survives() {
        let mut hood = paged_hood(Some(25), 24);
        hood.nodes.push(node("branch", "Root"));
        hood.edges.push(link("root", "branch", "uses"));
        let mut graph = ExploreGraph::default();
        graph.seed(&hood);
        unfold_all(&mut graph);
        graph.merge(&neighbourhood(
            "branch",
            vec![node("branch", "Root"), node("svc024", "Svc")],
            vec![link("branch", "svc024", "uses")],
        ));
        graph.visit("branch");
        assert_eq!(graph.next_page(stack_id()).map(|r| r.offset), Some(24));
        graph.absorb_page(stack_id(), &page(24, 1));
        graph.unfold(stack_id());
        graph.collapse("branch");
        let visible = graph.visible();
        assert!(visible.nodes.iter().any(|node| node.id == "svc024"));
        assert!(
            visible.edges.iter().any(|edge| {
                edge.from == "root" && edge.to == "svc024" && edge.relation == "uses"
            })
        );
    }

    #[test]
    fn given_unknown_totals_when_folded_then_count_is_member_count_and_no_page() {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(None, 30));
        assert_eq!(stack_count(&graph), Some(22));
        unfold_all(&mut graph);
        assert!(graph.next_page(stack_id()).is_none());
    }

    #[test]
    fn given_unknown_stack_when_next_page_then_none() {
        let graph = ExploreGraph::default();
        assert!(graph.next_page("stack:missing").is_none());
    }

    #[test]
    fn given_budget_full_when_pages_arrive_then_shown_nodes_stay_within_budget() {
        let mut nodes = vec![node("root", "Root")];
        for index in 0..(MAX_NODES - 2) {
            nodes.push(node(&format!("plain{index:03}"), "Plain"));
        }
        let mut hood = paged_hood(Some(30), 24);
        hood.nodes.extend(nodes.into_iter().skip(1));
        let mut graph = ExploreGraph::default();
        graph.seed(&hood);
        graph.absorb_page(stack_id(), &page(24, 6));
        for _ in 0..40 {
            if graph.unfold(stack_id()) == 0 {
                break;
            }
        }
        assert!(graph.node_count() <= MAX_NODES);
        assert!(graph.at_limit(), "the budget stopped the last unfold");
    }

    #[test]
    fn given_group_over_fold_threshold_when_unfolded_then_steps_are_bounded() {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(Some(FOLD_OVER + 20), FOLD_OVER + 20));
        let moved = graph.unfold(stack_id());
        assert!(moved <= UNFOLD_STEP);
    }

    fn grouped_hood(count: usize, members: usize) -> Hood {
        let mut nodes = vec![node("root", "Root")];
        let mut edges = Vec::new();
        for group in 0..count {
            for index in 0..members {
                let id = format!("g{group}-{index:02}");
                edges.push(link("root", &id, "uses"));
                nodes.push(node(&id, &format!("Kind{group}")));
            }
        }
        neighbourhood("root", nodes, edges)
    }

    #[test]
    fn given_six_groups_of_five_when_merged_then_three_visible_per_group_and_a_stack_of_two() {
        let mut graph = ExploreGraph::default();
        graph.seed(&grouped_hood(6, 5));
        let view = graph.visible();
        let stacks: Vec<_> = view
            .nodes
            .iter()
            .filter(|node| node.stack.is_some())
            .collect();
        assert_eq!(stacks.len(), 6);
        assert!(stacks.iter().all(|node| node.stack == Some(2)));
        let shown = view
            .nodes
            .iter()
            .filter(|node| node.stack.is_none())
            .count();
        assert_eq!(shown, 1 + 6 * 3, "root plus three visible per group");
    }

    #[test]
    fn given_four_members_on_wide_root_when_merged_then_all_shown() {
        let mut graph = ExploreGraph::default();
        graph.seed(&grouped_hood(5, 4));
        assert!(
            graph
                .visible()
                .nodes
                .iter()
                .all(|node| node.stack.is_none())
        );
    }

    #[test]
    fn given_partial_totals_when_stack_drawn_then_label_carries_a_trailing_plus() {
        let mut hood = paged_hood(Some(30), 24);
        hood.totals_partial = true;
        let mut graph = ExploreGraph::default();
        graph.seed(&hood);
        let label = graph
            .visible()
            .nodes
            .into_iter()
            .find(|node| node.id == stack_id())
            .map(|node| node.name);
        assert_eq!(label.as_deref(), Some("→ uses · 30+"));
    }

    #[test]
    fn given_pages_landing_after_the_room_check_when_each_unfolds_then_the_budget_holds()
    -> Result<(), String> {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(Some(2_000), 30));

        let mut arrivals = Vec::new();
        let mut offset = 30;
        for _ in 0..40 {
            arrivals.push(page(offset, 24));
            offset = offset.saturating_add(24);
        }
        for hood in &arrivals {
            graph.absorb_page(stack_id(), hood);
            graph.unfold(stack_id());
            if graph.node_count() > crate::explore::MAX_NODES {
                return Err(format!(
                    "{} resources drawn, over the budget of {}",
                    graph.node_count(),
                    crate::explore::MAX_NODES
                ));
            }
        }
        if !graph.at_limit() {
            return Err("the stack should have reached the budget".to_owned());
        }
        Ok(())
    }
}
