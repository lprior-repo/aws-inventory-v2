pub mod budget;
pub mod canvas;
mod fold;
pub mod history;
mod model;
mod paging;
pub mod panel;
pub mod pending;

pub use model::{
    ExploreGraph, GroupTotal, Hood, HoodEdge, HoodNode, Legend, LegendRow, Merge, NeighbourGroup,
    PageRequest, View, ViewEdge, ViewNode, source_words,
};
pub use panel::NeighbourRow;

pub const MAX_NODES: usize = 600;
pub const FOLD_OVER: usize = 12;
pub const FOLD_KEEP: usize = 8;
pub const UNFOLD_STEP: usize = 24;
pub const WIDE_FOLD_OVER: usize = 4;
pub const WIDE_GROUPS: usize = 4;
pub const WIDE_KEEP: usize = 3;
pub const PAGE_SIZE: usize = 24;

#[cfg(test)]
mod support {
    use super::{Hood, HoodEdge, HoodNode};

    pub fn node(id: &str, kind: &str) -> HoodNode {
        HoodNode {
            id: id.to_owned(),
            aws_id: id.to_owned(),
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
