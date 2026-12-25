//! Paging a stack past what is loaded: which bounded read brings its next members,
//! and how a page lands in the explorer.

use std::collections::BTreeSet;

use super::budget::{MAX_HELD, admit};
use super::model::ExploreGraph;
use super::{Hood, HoodNode, Merge, PAGE_SIZE, PageRequest};

impl ExploreGraph {
    /// Resources stored in memory, shown or folded.
    pub fn held(&self) -> usize {
        self.nodes.len()
    }

    /// Distinct resources in `nodes` that are not held yet: what a load would add to
    /// the held count. Every answer repeats its root and may repeat held neighbours,
    /// and those cost nothing.
    pub(super) fn unheld(&self, nodes: &[HoodNode]) -> usize {
        nodes
            .iter()
            .filter(|node| !self.nodes.contains_key(&node.id))
            .map(|node| node.id.as_str())
            .collect::<BTreeSet<_>>()
            .len()
    }

    /// Whether the held-resource cap is reached: no page can be stored until a release.
    pub fn held_full(&self) -> bool {
        self.held() >= MAX_HELD
    }

    /// Whether `stack_id` still has members in the store that only a page can bring, and
    /// the cap refuses that page.
    pub fn page_refused(&self, stack_id: &str) -> bool {
        let Some(stack) = self.stacks.get(stack_id) else {
            return false;
        };
        let more = stack.total.is_some_and(|total| stack.loaded < total);
        stack.members.is_empty() && more && self.held_full()
    }

    /// The read that fetches a stack's next page, when its members in memory are all
    /// out and the true total says more remain in the store. `None` otherwise, and
    /// always for a stack whose total is unknown, or while the held cap is reached.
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

    /// Stores one page of a stack's members as folded members, without showing them.
    /// The caller unfolds the stack to bring them out. Stored resources and edges are
    /// not duplicated; the stack's loaded count advances by the page size.
    pub fn absorb_page(&mut self, stack_id: &str, page: &Hood) -> Merge {
        let mut result = Merge::default();
        let incoming = self.unheld(&page.nodes);
        if admit(self.nodes.len(), incoming, MAX_HELD) < incoming {
            result.limit_reached = true;
            return result;
        }
        let Some(stack) = self.stacks.get(stack_id) else {
            return result;
        };
        let root = stack.root.clone();
        let kind = stack.kind.clone();
        let rows: Vec<_> = page
            .nodes
            .iter()
            .filter(|node| node.id != root && node.kind == kind)
            .collect();
        let fetched = rows.len();
        let mut added = Vec::new();
        for node in rows {
            if let Some(stored) = self.nodes.get_mut(&node.id) {
                stored.groups.insert(stack_id.to_owned());
                continue;
            }
            self.admit(
                node,
                &root,
                Some(stack_id.to_owned()),
                Some(stack_id.to_owned()),
            );
            added.push(node.id.clone());
        }
        if let Some(stack) = self.stacks.get_mut(stack_id) {
            stack.members.extend(added.iter().cloned());
            stack.loaded = stack.loaded.saturating_add(fetched);
            // When an empty page is received with a refreshed total, update the stack's
            // total to the refreshed count. This closes the pager when data has changed.
            if fetched == 0
                && !page.totals_partial
                && let Some(group_total) = page.totals.iter().find(|t| {
                    t.relation == stack.relation
                        && t.outgoing == stack.outgoing
                        && t.kind == stack.kind
                })
            {
                stack.total = Some(group_total.total);
                stack.partial = false;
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

    /// A root with one group of `total` `Svc` members (`uses`, outgoing), of which
    /// the first `loaded` are in the hood.
    fn paged_hood(total: Option<usize>, loaded: usize) -> Hood {
        let mut nodes = vec![node("root", "Root")];
        let mut edges = Vec::new();
        for index in 0..loaded {
            let id = format!("svc{index:03}");
            edges.push(link("root", &id, "uses"));
            nodes.push(node(&id, "Svc"));
        }
        let mut hood = neighbourhood("root", nodes, edges);
        if let Some(total) = total {
            hood.totals = vec![GroupTotal {
                relation: "uses".to_owned(),
                outgoing: true,
                kind: "Svc".to_owned(),
                total,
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

    /// Unfolds the stack until nothing more moves out.
    fn unfold_all(graph: &mut ExploreGraph) {
        while graph.unfold(stack_id()) > 0 {}
    }

    /// The page the store would return for members `offset..offset + limit`.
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

        // The page carries the held root plus six new members: exactly the room left.
        let merge = graph.absorb_page(stack_id(), &page(9_993, 6));

        assert!(!merge.limit_reached, "a page that fits was refused");
        assert_eq!(merge.added_nodes, 6);
        assert_eq!(graph.held(), MAX_HELD);
    }

    #[test]
    fn given_true_total_when_stack_counted_then_count_is_total_minus_visible() {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(Some(30), 30));
        // Groups: one, so eight stay visible; the other 22 are the stack.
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
        graph.absorb_page(stack_id(), &page(24, 6));
        assert!(graph.next_page(stack_id()).is_none(), "total reached");
        assert_eq!(
            stack_count(&graph),
            Some(6),
            "the six absorbed members stay hidden"
        );
        unfold_all(&mut graph);
        assert_eq!(stack_count(&graph), None, "the stack goes once it is empty");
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

    /// A root with `count` groups of `members` `Kind{n}` neighbours each.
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
        assert_eq!(label.as_deref(), Some("+22+ · Svc"));
    }

    #[test]
    fn given_pages_landing_after_the_room_check_when_each_unfolds_then_the_budget_holds()
    -> Result<(), String> {
        let mut graph = ExploreGraph::default();
        graph.seed(&paged_hood(Some(2_000), 30));
        // Several pages are asked for before any answer: each is checked against the
        // room it had, then lands, and must still be bounded at merge time.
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
