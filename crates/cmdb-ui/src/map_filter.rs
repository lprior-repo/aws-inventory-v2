use std::collections::HashSet;

use crate::data::Graph;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Direction {
    #[default]
    All,
    Incoming,
    Outgoing,
}

impl Direction {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Incoming,
            Self::Incoming => Self::Outgoing,
            Self::Outgoing => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All directions",
            Self::Incoming => "Incoming to selection",
            Self::Outgoing => "Outgoing from selection",
        }
    }
}

pub(crate) fn filtered(
    graph: &Graph,
    selected: Option<&str>,
    direction: Direction,
    query: &str,
) -> Option<Graph> {
    let query = query.trim().to_lowercase();
    if direction == Direction::All && query.is_empty() {
        return None;
    }
    let edges: Vec<_> = graph
        .edges
        .iter()
        .filter(|edge| {
            let matches_direction = match direction {
                Direction::All => true,
                Direction::Incoming => Some(edge.to.as_str()) == selected,
                Direction::Outgoing => Some(edge.from.as_str()) == selected,
            };
            matches_direction && (query.is_empty() || edge.label.to_lowercase().contains(&query))
        })
        .cloned()
        .collect();
    let endpoints: HashSet<_> = edges
        .iter()
        .flat_map(|edge| [edge.from.as_str(), edge.to.as_str()])
        .collect();
    let nodes = graph
        .nodes
        .iter()
        .filter(|row| Some(row.key.as_str()) == selected || endpoints.contains(row.key.as_str()))
        .map(|row| crate::data::Row {
            key: row.key.clone(),
            account: row.account.clone(),
            region: row.region.clone(),
            kind: row.kind.clone(),
            id: row.id.clone(),
            name: row.name.clone(),
            ..Default::default()
        })
        .collect();
    Some(Graph {
        nodes,
        edges,
        truncated: graph.truncated,
        postgres_fallback: graph.postgres_fallback,
        ..Graph::default()
    })
}
