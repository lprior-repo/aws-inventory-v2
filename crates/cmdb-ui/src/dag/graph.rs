use std::collections::{BTreeMap, BTreeSet};

pub const MAX_NODES: usize = 2_000;

pub const MAX_EDGES: usize = 4_000;

pub const MAX_LABEL_CHARS: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    Account,
    Region,
    Kind,
    Ec2,
    S3,
    Rds,
    Lambda,
    Other,
    Tag,
}

impl NodeKind {
    pub fn from_facet(facet: &str) -> Self {
        let service = facet.split("::").nth(1).map_or("", |value| value);
        match service.to_ascii_lowercase().as_str() {
            "ec2" => Self::Ec2,
            "s3" => Self::S3,
            "rds" => Self::Rds,
            "lambda" => Self::Lambda,
            _ => Self::Other,
        }
    }

    pub const fn accent(self) -> u32 {
        match self {
            Self::Account => 0x8f98a8,
            Self::Region => 0x5f8fbf,
            Self::Kind => 0x9b7bd4,
            Self::Ec2 => 0x5aa9e6,
            Self::S3 => 0x55c98a,
            Self::Rds => 0xc08be0,
            Self::Lambda => 0xe0b05a,
            Self::Other => 0x8f98a8,
            Self::Tag => 0x60bda5,
        }
    }

    pub const fn is_resource(self) -> bool {
        matches!(
            self,
            Self::Ec2 | Self::S3 | Self::Rds | Self::Lambda | Self::Other
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DagNode {
    id: String,
    label: String,
    kind: NodeKind,
    /// Changed within a week when the graph was built; drawn with a teal ring.
    recently_changed: bool,
    /// Explicit accent for this node; `None` uses the kind's accent.
    accent: Option<u32>,
}

impl DagNode {
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Accent colour as packed `0xRRGGBB`: the explicit one when the node was
    /// added with `add_node_styled`, otherwise the kind's.
    pub fn accent(&self) -> u32 {
        self.accent.unwrap_or_else(|| self.kind.accent())
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn kind(&self) -> NodeKind {
        self.kind
    }

    pub fn recently_changed(&self) -> bool {
        self.recently_changed
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DagEdge {
    pub from: usize,
    pub to: usize,
    pub relation: String,
    pub provenance: String,
    pub overlay: bool,
    pub layout: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DagGraph {
    nodes: Vec<DagNode>,
    edges: Vec<DagEdge>,
    index: BTreeMap<String, usize>,
    pairs: BTreeSet<(usize, usize, String, String)>,
    dropped_nodes: usize,
    dropped_edges: usize,
    /// Place nodes in a fixed-size grid in insertion order instead of by layers.
    grid_layout: bool,
    /// Draw edges faint unless a node or edge is hovered or selected, and label only those.
    quiet_edges: bool,
}

impl DagGraph {
    /// Switches this graph to the grid placement; the default is the layered one.
    pub fn set_grid_layout(&mut self, grid: bool) {
        self.grid_layout = grid;
    }

    pub fn grid_layout(&self) -> bool {
        self.grid_layout
    }

    /// Switches edges to the quiet style (faint, labelled only when hovered or selected).
    pub fn set_quiet_edges(&mut self, quiet: bool) {
        self.quiet_edges = quiet;
    }

    pub fn quiet_edges(&self) -> bool {
        self.quiet_edges
    }

    pub fn add_node(
        &mut self,
        kind: NodeKind,
        id: impl Into<String>,
        label: impl Into<String>,
    ) -> Option<usize> {
        self.insert_node(kind, id, label, None)
    }

    /// Adds a node drawn with an explicit accent (`0xRRGGBB`) instead of the
    /// kind's. A second label line (after `\n`) is the caption under the title.
    pub fn add_node_styled(
        &mut self,
        kind: NodeKind,
        id: impl Into<String>,
        label: impl Into<String>,
        accent: u32,
    ) -> Option<usize> {
        self.insert_node(kind, id, label, Some(accent))
    }

    fn insert_node(
        &mut self,
        kind: NodeKind,
        id: impl Into<String>,
        label: impl Into<String>,
        accent: Option<u32>,
    ) -> Option<usize> {
        let id = id.into();
        if let Some(&found) = self.index.get(id.as_str()) {
            return Some(found);
        }
        if self.nodes.len() >= MAX_NODES {
            self.dropped_nodes = self.dropped_nodes.saturating_add(1);
            return None;
        }
        let index = self.nodes.len();
        self.index.insert(id.clone(), index);
        self.nodes.push(DagNode {
            id,
            label: label.into(),
            kind,
            recently_changed: false,
            accent,
        });
        Some(index)
    }

    #[cfg(test)]
    pub fn add_edge(&mut self, from: usize, to: usize) -> bool {
        self.insert_edge(from, to, String::new(), String::new(), false, true)
    }

    pub fn add_overlay_edge(
        &mut self,
        from: usize,
        to: usize,
        relation: String,
        provenance: String,
    ) -> bool {
        self.insert_edge(from, to, relation, provenance, true, false)
    }

    pub fn add_hierarchy_edge(&mut self, from: usize, to: usize, relation: String) -> bool {
        self.insert_edge(from, to, relation, String::new(), false, true)
    }

    pub fn add_relationship_edge(
        &mut self,
        from: usize,
        to: usize,
        relation: String,
        provenance: String,
    ) -> bool {
        self.insert_edge(from, to, relation, provenance, true, true)
    }

    fn insert_edge(
        &mut self,
        from: usize,
        to: usize,
        relation: String,
        provenance: String,
        overlay: bool,
        layout: bool,
    ) -> bool {
        if self.nodes.get(from).is_none() || self.nodes.get(to).is_none() {
            return false;
        }
        let edge_key = (from, to, relation.clone(), provenance.clone());
        if self.pairs.contains(&edge_key) {
            return false;
        }
        if self.edges.len() >= MAX_EDGES {
            self.dropped_edges = self.dropped_edges.saturating_add(1);
            return false;
        }
        self.pairs.insert(edge_key);
        self.edges.push(DagEdge {
            from,
            to,
            relation,
            provenance,
            overlay,
            layout,
        });
        true
    }

    /// Marks a node as changed within a week; an index not in the graph is
    /// ignored.
    pub fn mark_recently_changed(&mut self, index: usize) {
        if let Some(node) = self.nodes.get_mut(index) {
            node.recently_changed = true;
        }
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    pub fn node(&self, index: usize) -> Option<&DagNode> {
        self.nodes.get(index)
    }

    pub fn nodes(&self) -> &[DagNode] {
        &self.nodes
    }

    pub fn edges(&self) -> &[DagEdge] {
        &self.edges
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn dropped_nodes(&self) -> usize {
        self.dropped_nodes
    }

    pub fn dropped_edges(&self) -> usize {
        self.dropped_edges
    }
}

pub fn truncate_label(text: &str) -> String {
    if text.chars().count() <= MAX_LABEL_CHARS {
        return text.to_owned();
    }
    let keep = MAX_LABEL_CHARS.saturating_sub(1);
    let mut out: String = text.chars().take(keep).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::{DagGraph, NodeKind};

    #[test]
    fn given_styled_node_when_read_then_explicit_accent_wins_and_plain_node_keeps_kind_accent() {
        let mut graph = DagGraph::default();
        let styled = graph.add_node_styled(NodeKind::Other, "a", "Subnet\nAWS::EC2", 0x55d9cb);
        let plain = graph.add_node(NodeKind::Ec2, "b", "Instance");
        let styled_accent = styled
            .and_then(|index| graph.node(index))
            .map(|node| node.accent());
        let plain_accent = plain
            .and_then(|index| graph.node(index))
            .map(|node| node.accent());
        assert_eq!(styled_accent, Some(0x55d9cb));
        assert_eq!(plain_accent, Some(NodeKind::Ec2.accent()));
    }
}
