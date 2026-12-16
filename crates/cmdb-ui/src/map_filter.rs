use std::collections::HashSet;

use crate::data::{FilteredGraph as Filtered, Graph};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Direction {
    #[default]
    All,
    Incoming,
    Outgoing,
}

impl Direction {
    /// The direction chosen at `index` in the direction select's options (All directions,
    /// Incoming, Outgoing); an index past the list is `All`.
    pub(crate) fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Incoming,
            2 => Self::Outgoing,
            _ => Self::All,
        }
    }

    /// The option the direction select shows for this direction.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All directions",
            Self::Incoming => "Incoming",
            Self::Outgoing => "Outgoing",
        }
    }
}

pub(crate) fn filtered<'a>(
    graph: &'a Graph,
    selected: Option<&str>,
    direction: Direction,
    query: &str,
) -> Option<Filtered<'a>> {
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
        .collect();
    let endpoints: HashSet<_> = edges
        .iter()
        .flat_map(|edge| [edge.from.as_str(), edge.to.as_str()])
        .collect();
    let nodes = graph
        .nodes
        .iter()
        .filter(|row| Some(row.key.as_str()) == selected || endpoints.contains(row.key.as_str()))
        .collect();
    Some(Filtered { nodes, edges })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::tests::real::fixtures::TestResult;

    fn row(key: &str) -> crate::data::Row {
        crate::data::Row {
            key: key.to_owned(),
            id: key.to_owned(),
            name: key.to_owned(),
            ..Default::default()
        }
    }

    fn edge(from: &str, to: &str, label: &str) -> crate::data::Edge {
        crate::data::Edge {
            from: from.to_owned(),
            to: to.to_owned(),
            label: label.to_owned(),
            provenance: "model".to_owned(),
        }
    }

    fn graph() -> Graph {
        Graph {
            nodes: vec![row("a"), row("b"), row("c"), row("d"), row("e")],
            edges: vec![
                edge("a", "b", "uses"),
                edge("b", "c", "backs up"),
                edge("d", "e", "watches"),
            ],
            truncated: true,
            ..Graph::default()
        }
    }

    fn keys<'a>(graph: &Filtered<'a>) -> Vec<&'a str> {
        graph.nodes.iter().map(|row| row.key.as_str()).collect()
    }

    fn labels<'a>(graph: &Filtered<'a>) -> Vec<&'a str> {
        graph.edges.iter().map(|edge| edge.label.as_str()).collect()
    }

    #[test]
    fn given_the_select_option_indices_when_chosen_then_they_map_to_the_directions() -> TestResult {
        assert_eq!(Direction::default(), Direction::All);
        assert_eq!(Direction::from_index(0), Direction::All);
        assert_eq!(Direction::from_index(1), Direction::Incoming);
        assert_eq!(Direction::from_index(2), Direction::Outgoing);
        assert_eq!(Direction::from_index(99), Direction::All);
        Ok(())
    }

    #[test]
    fn given_each_direction_when_its_label_is_read_then_it_names_the_option() -> TestResult {
        assert_eq!(Direction::All.label(), "All directions");
        assert_eq!(Direction::Incoming.label(), "Incoming");
        assert_eq!(Direction::Outgoing.label(), "Outgoing");
        Ok(())
    }

    #[test]
    fn no_filter_returns_none_so_the_full_neighborhood_is_shown() -> TestResult {
        assert!(filtered(&graph(), None, Direction::All, "").is_none());
        assert!(filtered(&graph(), Some("a"), Direction::All, "   ").is_none());
        Ok(())
    }

    #[test]
    fn incoming_keeps_only_edges_pointing_at_the_selection() -> TestResult {
        let source = graph();
        let filtered = filtered(&source, Some("b"), Direction::Incoming, "")
            .ok_or("expected a filtered graph")?;
        assert_eq!(labels(&filtered), ["uses"]);
        assert_eq!(keys(&filtered), ["a", "b"]);
        Ok(())
    }

    #[test]
    fn outgoing_keeps_only_edges_leaving_the_selection() -> TestResult {
        let source = graph();
        let filtered = filtered(&source, Some("b"), Direction::Outgoing, "")
            .ok_or("expected a filtered graph")?;
        assert_eq!(labels(&filtered), ["backs up"]);
        assert_eq!(keys(&filtered), ["b", "c"]);
        Ok(())
    }

    #[test]
    fn outgoing_on_a_leaf_keeps_the_selection_alone_with_no_edges() -> TestResult {
        let source = graph();
        let filtered = filtered(&source, Some("c"), Direction::Outgoing, "")
            .ok_or("expected a filtered graph")?;
        assert!(filtered.edges.is_empty());
        assert_eq!(keys(&filtered), ["c"]);
        Ok(())
    }

    #[test]
    fn direction_with_no_selection_keeps_nothing() -> TestResult {
        let source = graph();
        let filtered =
            filtered(&source, None, Direction::Incoming, "").ok_or("expected a filtered graph")?;
        assert!(filtered.edges.is_empty());
        assert!(filtered.nodes.is_empty());
        Ok(())
    }

    #[test]
    fn relation_query_matches_case_insensitively_after_trimming() -> TestResult {
        let source = graph();
        let filtered = filtered(&source, None, Direction::All, "  BACKS ")
            .ok_or("expected a filtered graph")?;
        assert_eq!(labels(&filtered), ["backs up"]);
        assert_eq!(keys(&filtered), ["b", "c"]);
        Ok(())
    }

    #[test]
    fn relation_query_and_direction_narrow_together() -> TestResult {
        let source = graph();
        let filtered = filtered(&source, Some("b"), Direction::Outgoing, "uses")
            .ok_or("expected a filtered graph")?;
        assert!(filtered.edges.is_empty());
        assert_eq!(keys(&filtered), ["b"]);
        Ok(())
    }

    #[test]
    fn query_with_no_match_yields_an_empty_graph_not_none() -> TestResult {
        let source = graph();
        let filtered = filtered(&source, None, Direction::All, "no such relation")
            .ok_or("expected a filtered graph")?;
        assert!(filtered.edges.is_empty());
        assert!(filtered.nodes.is_empty());
        Ok(())
    }

    #[test]
    fn filtered_graph_borrows_rows_and_edges_until_dag_projection() -> TestResult {
        let mut source = graph();
        let first = source.nodes.first_mut().ok_or("missing node")?;
        first.record_bytes = Some(4096);
        first.tags.push(inventory_read::model::ResourceTag {
            key: "env".to_owned(),
            value: "prod".to_owned(),
        });
        let view = filtered(&source, Some("a"), Direction::Outgoing, "")
            .ok_or("expected a filtered graph")?;
        assert!(std::ptr::eq(
            *view.nodes.first().ok_or("missing row")?,
            source.nodes.first().ok_or("missing source")?
        ));
        assert!(std::ptr::eq(
            *view.edges.first().ok_or("missing edge")?,
            source.edges.first().ok_or("missing source")?
        ));
        let (actual, relationships) = crate::dag::builder::from_filtered(view);
        assert!(relationships);
        let expected = Graph {
            nodes: vec![row("a"), row("b")],
            edges: vec![edge("a", "b", "uses")],
            ..Graph::default()
        };
        assert_eq!(
            actual,
            crate::dag::builder::from_relationship_graph(&expected)
        );
        assert!(source.truncated);
        assert!(!source.postgres_fallback);
        assert!(filtered(&source, None, Direction::All, "").is_none());
        Ok(())
    }

    #[test]
    fn filtered_rows_keep_identity_and_per_row_detail_when_borrowed() -> TestResult {
        let mut source = graph();
        if let Some(first) = source.nodes.first_mut() {
            first.tags.push(inventory_read::model::ResourceTag {
                key: "env".to_owned(),
                value: "prod".to_owned(),
            });
            first.record_bytes = Some(4096);
        }
        let filtered = filtered(&source, Some("a"), Direction::Outgoing, "")
            .ok_or("expected a filtered graph")?;
        assert_eq!(
            filtered.nodes.len(),
            2,
            "only the selection and its neighbours"
        );
        let first = filtered.nodes.first().ok_or("missing first node")?;
        assert_eq!(first.key, "a");
        assert_eq!(first.tags.len(), 1, "borrowed rows keep their tags");
        assert_eq!(
            first.record_bytes,
            Some(4096),
            "borrowed rows keep their detail"
        );
        Ok(())
    }

    #[test]
    fn filtered_graph_preserves_truncation_and_fallback_flags() -> TestResult {
        let source = graph();
        let filtered =
            filtered(&source, None, Direction::All, "uses").ok_or("expected a filtered graph")?;
        assert!(source.truncated);
        assert!(!source.postgres_fallback);
        assert_eq!(labels(&filtered), ["uses"]);
        Ok(())
    }
}
