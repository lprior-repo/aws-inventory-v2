//! Explorer model behind the Relationships view: a pure accumulator that merges
//! the neighbourhoods the graph loader returns, folds crowded neighbours into
//! stack nodes, and answers what the canvas, legend and search need. Nothing
//! here touches widgets or the database.

pub mod canvas;
mod fold;
mod model;
mod paging;
pub mod panel;
pub mod pending;

pub use model::{
    ExploreGraph, GroupTotal, Hood, HoodEdge, HoodNode, Legend, LegendRow, Merge, NeighbourGroup,
    PageRequest, View, ViewEdge, ViewNode, source_words,
};
pub use panel::NeighbourRow;

/// Most resources one explorer stores, folded or shown; stack nodes count too.
pub const MAX_NODES: usize = 600;
/// Most resources one explorer holds in memory, shown or folded. A load that would
/// go past it is refused and the explorer says so.
pub const MAX_HELD: usize = 10_000;
/// An expansion that adds more new neighbours than this, sharing kind, relation
/// and direction, folds them into one stack node.
pub const FOLD_OVER: usize = 12;
/// Neighbours of a folded group that stay visible, first by name.
pub const FOLD_KEEP: usize = 8;
/// Members moved out of a stack by one unfold step.
pub const UNFOLD_STEP: usize = 24;
/// On a root with more than `WIDE_GROUPS` groups, a group with more than this many
/// members folds: its `WIDE_KEEP` first members stay visible, the rest go to its stack.
pub const WIDE_FOLD_OVER: usize = 4;
/// Above this many neighbour groups a root keeps `WIDE_KEEP` members visible per group.
pub const WIDE_GROUPS: usize = 4;
/// Members visible per group when the root has more than `WIDE_GROUPS` groups.
pub const WIDE_KEEP: usize = 3;
/// Members a stack fetches per page from the store.
pub const PAGE_SIZE: usize = 24;

#[cfg(test)]
mod support {
    use super::{Hood, HoodEdge, HoodNode};

    pub fn node(id: &str, kind: &str) -> HoodNode {
        HoodNode {
            id: id.to_owned(),
            name: id.to_owned(),
            kind: kind.to_owned(),
        }
    }

    pub fn link(from: &str, to: &str, relation: &str) -> HoodEdge {
        HoodEdge {
            from: from.to_owned(),
            to: to.to_owned(),
            relation: relation.to_owned(),
            source: "model".to_owned(),
        }
    }

    pub fn neighbourhood(root: &str, nodes: Vec<HoodNode>, edges: Vec<HoodEdge>) -> Hood {
        Hood {
            root: root.to_owned(),
            nodes,
            edges,
            totals: Vec::new(),
            totals_partial: false,
            truncated: false,
        }
    }

    /// A root of kind `Root` with `count` neighbours of `kind`, each linked by
    /// `uses` outgoing; ids sort by index so name order is predictable.
    pub fn fan(root: &str, prefix: &str, kind: &str, count: usize) -> Hood {
        let mut nodes = vec![node(root, "Root")];
        let mut edges = Vec::new();
        for index in 0..count {
            let id = format!("{prefix}{index:03}");
            edges.push(link(root, &id, "uses"));
            nodes.push(node(&id, kind));
        }
        neighbourhood(root, nodes, edges)
    }
}
