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
    #[must_use]
    pub fn from_facet(facet: &str) -> Self {
        let service = crate::dag::estate::model::service_of(facet);
        match service.to_ascii_lowercase().as_str() {
            "ec2" => Self::Ec2,
            "s3" => Self::S3,
            "rds" => Self::Rds,
            "lambda" => Self::Lambda,
            _ => Self::Other,
        }
    }

    #[must_use]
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

    #[must_use]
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
    recently_changed: bool,
    accent: Option<u32>,
}

impl DagNode {
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn accent(&self) -> u32 {
        self.accent.unwrap_or_else(|| self.kind.accent())
    }

    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn kind(&self) -> NodeKind {
        self.kind
    }

    #[must_use]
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

#[derive(Clone, Copy)]
struct EdgeFlags {
    overlay: bool,
    layout: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DagGraph {
    nodes: Vec<DagNode>,
    edges: Vec<DagEdge>,
    index: BTreeMap<String, usize>,
    pairs: BTreeSet<(usize, usize, String, String)>,
    dropped_nodes: usize,
    dropped_edges: usize,
    grid_layout: bool,
    center_kind: Option<usize>,
    quiet_edges: bool,
}

impl DagGraph {
    pub fn set_grid_layout(&mut self, grid: bool) {
        self.grid_layout = grid;
    }

    #[must_use]
    pub fn grid_layout(&self) -> bool {
        self.grid_layout
    }

    pub fn center_kind(&mut self, kind: &str) {
        self.center_kind = self.index_of(kind);
    }

    #[must_use]
    pub fn kind_center(&self) -> Option<usize> {
        self.center_kind
    }

    pub fn set_quiet_edges(&mut self, quiet: bool) {
        self.quiet_edges = quiet;
    }

    #[must_use]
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
        let inner_id = id.into();
        if let Some(&found) = self.index.get(inner_id.as_str()) {
            return Some(found);
        }
        if self.nodes.len() >= MAX_NODES {
            self.dropped_nodes = self.dropped_nodes.saturating_add(1);
            return None;
        }
        let index = self.nodes.len();
        self.index.insert(inner_id.clone(), index);
        self.nodes.push(DagNode {
            id: inner_id,
            label: label.into(),
            kind,
            recently_changed: false,
            accent,
        });
        Some(index)
    }

    #[cfg(test)]
    pub fn add_edge(&mut self, from: usize, to: usize) -> bool {
        self.insert_edge(
            from,
            to,
            String::new(),
            String::new(),
            EdgeFlags {
                overlay: false,
                layout: true,
            },
        )
    }

    pub fn add_overlay_edge(
        &mut self,
        from: usize,
        to: usize,
        relation: String,
        provenance: String,
    ) -> bool {
        self.insert_edge(
            from,
            to,
            relation,
            provenance,
            EdgeFlags {
                overlay: true,
                layout: false,
            },
        )
    }

    pub fn add_hierarchy_edge(&mut self, from: usize, to: usize, relation: String) -> bool {
        self.insert_edge(
            from,
            to,
            relation,
            String::new(),
            EdgeFlags {
                overlay: false,
                layout: true,
            },
        )
    }

    pub fn add_relationship_edge(
        &mut self,
        from: usize,
        to: usize,
        relation: String,
        provenance: String,
    ) -> bool {
        self.insert_edge(
            from,
            to,
            relation,
            provenance,
            EdgeFlags {
                overlay: true,
                layout: true,
            },
        )
    }

    fn insert_edge(
        &mut self,
        from: usize,
        to: usize,
        relation: String,
        provenance: String,
        flags: EdgeFlags,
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
            overlay: flags.overlay,
            layout: flags.layout,
        });
        true
    }

    pub fn mark_recently_changed(&mut self, index: usize) {
        if let Some(node) = self.nodes.get_mut(index) {
            node.recently_changed = true;
        }
    }

    #[must_use]
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    #[must_use]
    pub fn node(&self, index: usize) -> Option<&DagNode> {
        self.nodes.get(index)
    }

    #[must_use]
    pub fn nodes(&self) -> &[DagNode] {
        &self.nodes
    }

    #[must_use]
    pub fn edges(&self) -> &[DagEdge] {
        &self.edges
    }

    #[cfg(test)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    #[cfg(test)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    #[must_use]
    pub fn dropped_nodes(&self) -> usize {
        self.dropped_nodes
    }

    #[must_use]
    pub fn dropped_edges(&self) -> usize {
        self.dropped_edges
    }
}

#[must_use]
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
    fn api_only_service_facets_use_the_same_resource_colors() {
        for (service, expected) in [
            ("EC2", NodeKind::Ec2),
            ("s3", NodeKind::S3),
            ("RDS", NodeKind::Rds),
            ("Lambda", NodeKind::Lambda),
        ] {
            for prefix in ["AWS", "AWS::ApiOnly"] {
                assert_eq!(
                    NodeKind::from_facet(&format!("{prefix}::{service}::Resource")),
                    expected
                );
            }
        }
        assert_eq!(
            NodeKind::from_facet("AWS::ApiOnly::Ec2TagDescription"),
            NodeKind::Other
        );
    }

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
