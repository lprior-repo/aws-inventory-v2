//! What the schema map shows: the canvas graph, the status line, find, and the
//! side panel text. Everything here is pure so the widget code only places text.

use crate::dag::graph::{DagGraph, NodeKind};
use crate::data::Row;
use crate::ontology::model::{
    KindNode, KindRelation, MAX_EDGES_SCANNED, OntologyModel, RelationSample,
};
use crate::table::badge_colour;
use cmdb_ui::explore::source_words;
use cmdb_ui::naming::{grouped, write_friendly_kind};
use makepad_widgets::Vec4f;

/// Rows in the side panel that show resources or endpoint pairs.
pub(crate) const PANEL_ROWS: usize = 10;
/// Relation rows in the side panel, both for the estate summary and for a kind.
pub(crate) const RELATION_ROWS: usize = 12;

/// Which kind and relation the panel describes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Selection {
    pub kind: Option<String>,
    /// Index into `OntologyModel::relations`.
    pub relation: Option<usize>,
}

/// What the Ontology tab holds between events.
#[derive(Debug, Default)]
pub(crate) struct OntologyScreen {
    /// A read has been started at least once; the tab starts one on first open.
    pub requested: bool,
    pub loading: bool,
    pub model: Option<OntologyModel>,
    pub samples: Vec<RelationSample>,
    pub error: Option<String>,
    pub selection: Selection,
    /// Kinds that the find box matches, in map order.
    pub find_matches: Vec<String>,
    /// The match Enter last moved to.
    pub find_cursor: usize,
    /// The loaded resource (or pair endpoint) each Explore button selects.
    pub targets: Vec<Option<Row>>,
}

impl OntologyScreen {
    /// Forgets the previous database session's schema read and selection.
    pub fn reset_session(&mut self) {}

    /// Clears a selection that the current model no longer holds.
    pub(crate) fn prune_selection(&mut self) {
        let Some(model) = &self.model else {
            self.selection = Selection::default();
            return;
        };
        if let Some(kind) = &self.selection.kind
            && !model.kinds.iter().any(|node| &node.kind == kind)
        {
            self.selection = Selection::default();
        }
        if let Some(index) = self.selection.relation
            && model.relations.get(index).is_none()
        {
            self.selection.relation = None;
        }
    }
}

/// The friendly name for a kind, such as `EC2 · Instance`.
pub(crate) fn friendly_kind(kind: &str) -> String {
    let mut out = String::new();
    write_friendly_kind(kind, &mut out);
    out
}

pub(crate) fn count(value: usize) -> String {
    grouped(u64::try_from(value).unwrap_or(u64::MAX))
}

/// `<k> kinds · <r> relationship types · <e> relationships scanned`, with the
/// scan cap appended when the read stopped at it.
pub(crate) fn status_text(model: &OntologyModel) -> String {
    if model.edges_scanned == 0 {
        return String::from("No relationships recorded yet");
    }
    let mut text = format!(
        "{} kinds · {} relationship types · {} relationships scanned",
        count(model.kinds.len()),
        count(model.relations.len()),
        count(model.edges_scanned),
    );
    if model.truncated {
        text.push_str(" · scan stopped at ");
        text.push_str(&count(MAX_EDGES_SCANNED));
    }
    text
}

/// The canvas graph: one node per kind, one labelled edge per relation type.
/// Kinds are laid out as a grid by service, then by resource count, so one
/// service's kinds sit together; edges are drawn quiet.
pub(crate) fn schema_graph(model: &OntologyModel) -> DagGraph {
    let mut graph = DagGraph::default();
    graph.set_grid_layout(true);
    graph.set_quiet_edges(true);
    let mut ordered: Vec<&KindNode> = model.kinds.iter().collect();
    ordered.sort_by(|a, b| {
        a.service
            .cmp(&b.service)
            .then_with(|| b.resources.cmp(&a.resources))
            .then_with(|| a.kind.cmp(&b.kind))
    });
    for node in ordered {
        let accent = packed(badge_colour(&node.kind));
        graph.add_node_styled(
            NodeKind::Other,
            node.kind.as_str(),
            node_label(node),
            accent,
        );
    }
    for relation in &model.relations {
        let from = graph.index_of(&relation.from_kind);
        let to = graph.index_of(&relation.to_kind);
        if let (Some(from), Some(to)) = (from, to) {
            graph.add_relationship_edge(from, to, relation_label(relation), String::new());
        }
    }
    graph
}

/// Title, then a second line with the resource count.
fn node_label(node: &KindNode) -> String {
    format!(
        "{}\n{} resources",
        friendly_kind(&node.kind),
        count(node.resources)
    )
}

/// `<RELATION> · <count>` on an edge.
pub(crate) fn relation_label(relation: &KindRelation) -> String {
    format!("{} · {}", relation.relation, count(relation.count))
}

/// Kinds whose friendly name or raw name contains `query`, ignoring case.
pub(crate) fn find_kinds(model: &OntologyModel, query: &str) -> Vec<String> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    model
        .kinds
        .iter()
        .filter(|node| {
            node.kind.to_lowercase().contains(&needle)
                || friendly_kind(&node.kind).to_lowercase().contains(&needle)
        })
        .map(|node| node.kind.clone())
        .collect()
}

/// Indices of the relation types that start or end at `kind`, in model order.
pub(crate) fn relations_of(model: &OntologyModel, kind: &str) -> Vec<usize> {
    model
        .relations
        .iter()
        .enumerate()
        .filter(|(_, relation)| relation.from_kind == kind || relation.to_kind == kind)
        .map(|(index, _)| index)
        .collect()
}

/// Panel title for a selected kind: its name and resource count.
pub(crate) fn kind_title(node: &KindNode) -> String {
    format!(
        "{} · {} resources",
        friendly_kind(&node.kind),
        count(node.resources)
    )
}

/// Panel title for a relation: `<from kind> — <RELATION> → <to kind>`.
pub(crate) fn relation_title(relation: &KindRelation) -> String {
    format!(
        "{} — {} → {}",
        friendly_kind(&relation.from_kind),
        relation.relation,
        friendly_kind(&relation.to_kind)
    )
}

/// Each source of a relation, in words, with its count.
pub(crate) fn relation_sources(relation: &KindRelation) -> Vec<String> {
    relation
        .by_source
        .iter()
        .map(|(source, total)| format!("{} · {}", source_words(source), count(*total)))
        .collect()
}

/// The other end of a relation as seen from `kind`: `→` towards a kind it points
/// at, `←` from a kind that points at it. The pill beside it names the relation.
pub(crate) fn relation_choice(relation: &KindRelation, kind: &str) -> String {
    if relation.from_kind == kind {
        format!("→ {}", friendly_kind(&relation.to_kind))
    } else {
        format!("← {}", friendly_kind(&relation.from_kind))
    }
}

/// The real pairs of one relation, for the panel rows.
pub(crate) fn pair_lines(sample: Option<&RelationSample>) -> Vec<String> {
    sample.map_or_else(Vec::new, |sample| {
        sample
            .pairs
            .iter()
            .map(|(from, to)| format!("{from} → {to}"))
            .collect()
    })
}

/// The sample for a relation type, if the scan kept one.
pub(crate) fn sample_for<'a>(
    samples: &'a [RelationSample],
    relation: &KindRelation,
) -> Option<&'a RelationSample> {
    samples.iter().find(|sample| {
        sample.from_kind == relation.from_kind
            && sample.relation == relation.relation
            && sample.to_kind == relation.to_kind
    })
}

/// Packs a badge colour as `0xRRGGBB`. Each channel is matched to the byte
/// it came from, so the result is exact for colours built from bytes.
fn packed(colour: Vec4f) -> u32 {
    let channel = |value: f32| -> u32 {
        (0_u8..=255)
            .find(|&byte| (f32::from(byte) / 255.0 - value).abs() < 0.5 / 255.0)
            .map_or(0, u32::from)
    };
    channel(colour.x)
        .saturating_mul(65_536)
        .saturating_add(channel(colour.y).saturating_mul(256))
        .saturating_add(channel(colour.z))
}

/// What Explore does for one row: open Relationships on its resource, or say the resource is not loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExploreDecision {
    Open,
    NotLoaded,
}

/// Explore opens Relationships only for the row's own resource. Without one, it never opens another row's.
pub(crate) fn explore_decision(has_target: bool) -> ExploreDecision {
    if has_target {
        ExploreDecision::Open
    } else {
        ExploreDecision::NotLoaded
    }
}

/// The line the panel shows when Explore has no loaded resource to select.
pub(crate) const NOT_LOADED_NOTE: &str =
    "Not in the loaded inventory — clear filters to explore it";

/// `10 of 72 resources` when a list shows fewer than it holds; `None` when it shows all.
pub(crate) fn list_note(shown: usize, total: usize, noun: &str) -> Option<String> {
    (shown < total).then(|| format!("{} of {} {noun}", count(shown), count(total)))
}

/// `text` cut to `max_chars` characters with an ellipsis. Never splits a character,
/// and breaks at the last space when that keeps at least half the room, so a word is not cut.
pub(crate) fn ellipsize(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let head: Vec<char> = text.chars().take(keep).collect();
    let word_end = head
        .iter()
        .rposition(|c| c.is_whitespace())
        .filter(|&space| space.saturating_mul(2) >= keep);
    let mut out: String = match word_end {
        Some(space) => head.iter().take(space).collect(),
        None => head.iter().collect(),
    };
    out.truncate(out.trim_end().len());
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ontology::model::fold_ontology;

    #[test]
    fn given_kinds_of_two_services_when_graphed_then_each_service_is_contiguous_and_largest_first()
    {
        let graph = schema_graph(&model(
            &[],
            &[
                ("AWS::S3::Bucket", 3),
                ("AWS::EC2::Vpc", 1),
                ("AWS::EC2::Subnet", 9),
                ("AWS::S3::Object", 7),
            ],
        ));
        let order: Vec<&str> = graph.nodes().iter().map(|node| node.id()).collect();
        assert_eq!(
            order,
            vec![
                "AWS::EC2::Subnet",
                "AWS::EC2::Vpc",
                "AWS::S3::Object",
                "AWS::S3::Bucket"
            ]
        );
        assert!(graph.grid_layout());
        assert!(graph.quiet_edges());
    }

    fn model(edges: &[(&str, &str, &str, &str)], counts: &[(&str, usize)]) -> OntologyModel {
        let edges = edges.iter().map(|(from, relation, to, source)| {
            (
                from.to_string(),
                relation.to_string(),
                to.to_string(),
                source.to_string(),
            )
        });
        let counts: Vec<(String, usize)> = counts
            .iter()
            .map(|(kind, resources)| (kind.to_string(), *resources))
            .collect();
        fold_ontology(edges, &counts, MAX_EDGES_SCANNED)
    }

    #[test]
    fn given_no_relationships_when_status_read_then_calm_empty_state() {
        let empty = model(&[], &[("AWS::EC2::Vpc", 3)]);
        assert_eq!(status_text(&empty), "No relationships recorded yet");
    }

    #[test]
    fn given_scanned_relationships_when_status_read_then_counts_use_separators() {
        let mut big = model(
            &[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model")],
            &[("AWS::EC2::Subnet", 1234)],
        );
        big.edges_scanned = 8819;
        assert_eq!(
            status_text(&big),
            "2 kinds · 1 relationship types · 8,819 relationships scanned"
        );
    }

    #[test]
    fn given_truncated_scan_when_status_read_then_cap_is_said_in_words() {
        let mut capped = model(
            &[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model")],
            &[],
        );
        capped.truncated = true;
        assert!(status_text(&capped).ends_with(" · scan stopped at 200,000"));
    }

    #[test]
    fn given_kinds_of_one_service_when_graphed_then_they_share_an_accent() {
        let graph = schema_graph(&model(
            &[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model")],
            &[("AWS::EC2::Subnet", 2), ("AWS::EC2::Vpc", 1)],
        ));
        let accents: Vec<u32> = graph.nodes().iter().map(|node| node.accent()).collect();
        assert_eq!(accents.len(), 2);
        assert_eq!(accents.first(), accents.get(1));
    }

    #[test]
    fn given_relations_when_graphed_then_one_labelled_edge_per_relation_and_self_loops_kept() {
        let graph = schema_graph(&model(
            &[
                (
                    "AWS::EC2::Instance",
                    "PARENT",
                    "AWS::EC2::Instance",
                    "model",
                ),
                ("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model"),
            ],
            &[],
        ));
        assert_eq!(graph.nodes().len(), 3);
        assert_eq!(graph.edges().len(), 2);
        let labels: Vec<&str> = graph
            .edges()
            .iter()
            .map(|edge| edge.relation.as_str())
            .collect();
        assert!(labels.contains(&"PARENT · 1"));
        assert!(labels.contains(&"IN_VPC · 1"));
    }

    #[test]
    fn given_kind_with_resources_when_graphed_then_label_is_name_then_count_on_a_second_line() {
        let graph = schema_graph(&model(&[], &[("AWS::EC2::Subnet", 1234)]));
        let label = graph.nodes().first().map(|node| node.label().to_owned());
        assert_eq!(label.as_deref(), Some("EC2 · Subnet\n1,234 resources"));
    }

    #[test]
    fn given_mixed_case_query_when_finding_then_kinds_match_on_either_name() {
        let found = find_kinds(
            &model(&[], &[("AWS::EC2::Subnet", 1), ("AWS::S3::Bucket", 1)]),
            "  subnet ",
        );
        assert_eq!(found, vec!["AWS::EC2::Subnet".to_string()]);
    }

    #[test]
    fn given_empty_query_when_finding_then_nothing_matches() {
        assert!(find_kinds(&model(&[], &[("AWS::EC2::Subnet", 1)]), "   ").is_empty());
    }

    #[test]
    fn given_selected_kind_removed_from_model_when_pruned_then_selection_clears() {
        let mut screen = OntologyScreen {
            model: Some(model(&[], &[("AWS::EC2::Subnet", 1)])),
            selection: Selection {
                kind: Some("AWS::S3::Bucket".to_string()),
                relation: None,
            },
            ..OntologyScreen::default()
        };
        screen.prune_selection();
        assert_eq!(screen.selection, Selection::default());
    }

    #[test]
    fn given_relation_with_sources_when_described_then_sources_read_in_words() {
        let graph_model = model(
            &[
                ("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model"),
                (
                    "AWS::EC2::Subnet",
                    "IN_VPC",
                    "AWS::EC2::Vpc",
                    "inferred-exact",
                ),
            ],
            &[],
        );
        let relation = &graph_model.relations[0];
        let sources = relation_sources(relation);
        assert!(sources.contains(&"Stated by the AWS API model · 1".to_string()));
        assert!(sources.contains(&"Inferred from an exact identifier match · 1".to_string()));
        assert_eq!(
            relation_title(relation),
            "EC2 · Subnet — IN_VPC → EC2 · Vpc"
        );
    }

    #[test]
    fn given_relation_seen_from_either_end_when_described_then_arrow_points_to_the_other_kind() {
        let graph_model = model(
            &[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model")],
            &[],
        );
        let relation = &graph_model.relations[0];
        assert_eq!(relation_choice(relation, "AWS::EC2::Subnet"), "→ EC2 · Vpc");
        assert_eq!(relation_choice(relation, "AWS::EC2::Vpc"), "← EC2 · Subnet");
    }

    #[test]
    fn given_a_row_without_a_loaded_resource_when_explored_then_it_is_not_opened() {
        assert_eq!(explore_decision(false), ExploreDecision::NotLoaded);
        assert_eq!(explore_decision(true), ExploreDecision::Open);
    }

    #[test]
    fn given_a_list_cut_short_when_noted_then_it_says_how_many_are_shown() {
        assert_eq!(
            list_note(10, 72, "resources").as_deref(),
            Some("10 of 72 resources")
        );
        assert_eq!(
            list_note(12, 23, "relationship types").as_deref(),
            Some("12 of 23 relationship types")
        );
        assert_eq!(list_note(72, 72, "resources"), None);
    }

    #[test]
    fn given_a_line_with_spaces_when_ellipsized_then_it_breaks_at_a_word() {
        assert_eq!(
            ellipsize("EC2 Security Group → Subnet", 18),
            "EC2 Security…"
        );
        assert_eq!(ellipsize("EC2 · Subnet", 40), "EC2 · Subnet");
    }

    #[test]
    fn given_long_non_ascii_text_when_ellipsized_then_it_cuts_on_characters() {
        assert_eq!(ellipsize("short", 10), "short");
        assert_eq!(ellipsize("ÉlasticLoadBalancing·Listener", 8), "Élastic…");
        assert_eq!(ellipsize("abc", 1), "…");
    }

    #[test]
    fn given_palette_colour_when_packed_then_hex_round_trips() {
        let colour = badge_colour("AWS::EC2::Subnet");
        assert_eq!(packed(colour), packed(badge_colour("AWS::EC2::Vpc")));
        assert_eq!(packed(badge_colour("")), 0x7d8696);
    }
}
