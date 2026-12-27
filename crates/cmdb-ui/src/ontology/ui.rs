use crate::dag::graph::{DagGraph, NodeKind};
use crate::data::Row;
use crate::ontology::model::{
    KindNode, KindRelation, MAX_EDGES_SCANNED, OntologyModel, RelationSample,
};
use crate::table::badge_colour;
use cmdb_ui::explore::source_words;
use cmdb_ui::naming::{grouped, write_friendly_kind};
use makepad_widgets::Vec4f;

pub(crate) const PANEL_ROWS: usize = 10;
pub(crate) const RELATION_ROWS: usize = 12;

pub(crate) type RelationKey = (String, String, String);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Selection {
    pub kind: Option<String>,
    pub relation: Option<RelationKey>,
}

pub(crate) fn relation_key(relation: &KindRelation) -> RelationKey {
    (
        relation.from_kind.clone(),
        relation.relation.clone(),
        relation.to_kind.clone(),
    )
}

fn is_relation(relation: &KindRelation, key: &RelationKey) -> bool {
    relation.from_kind == key.0 && relation.relation == key.1 && relation.to_kind == key.2
}

pub(crate) fn is_selected(relation: &KindRelation, selection: &Selection) -> bool {
    selection
        .relation
        .as_ref()
        .is_some_and(|key| is_relation(relation, key))
}

pub(crate) fn selected_relation<'a>(
    model: &'a OntologyModel,
    selection: &Selection,
) -> Option<&'a KindRelation> {
    let key = selection.relation.as_ref()?;
    model
        .relations
        .iter()
        .find(|relation| is_relation(relation, key))
}

#[derive(Debug, Default)]
pub(crate) struct OntologyScreen {
    pub requested: bool,
    pub refresh_pending: bool,
    pub loading: bool,
    pub model: Option<OntologyModel>,
    pub samples: Vec<RelationSample>,
    pub error: Option<String>,
    pub selection: Selection,
    pub find_query: String,
    pub find_matches: Vec<String>,
    pub find_cursor: usize,
    pub targets: Vec<Option<Row>>,
}

impl OntologyScreen {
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
        if let Some(key) = &self.selection.relation
            && !model
                .relations
                .iter()
                .any(|relation| is_relation(relation, key))
        {
            self.selection.relation = None;
        }
    }

    pub fn reset_session(&mut self) {
        *self = Self::default();
    }
}

pub(crate) fn friendly_kind(kind: &str) -> String {
    let mut out = String::new();
    write_friendly_kind(kind, &mut out);
    out
}

pub(crate) fn count(value: usize) -> String {
    grouped(u64::try_from(value).unwrap_or(u64::MAX))
}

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
        match model.stopped_after_secs {
            Some(seconds) => text.push_str(&format!(" · scan stopped after {seconds} s")),
            None => {
                text.push_str(" · scan stopped at ");
                text.push_str(&count(MAX_EDGES_SCANNED));
            }
        }
    }
    text
}

#[derive(Debug, Default)]
pub(crate) struct SchemaGraph {
    pub graph: DagGraph,
    pub relation_of_edge: Vec<usize>,
    pub undrawn_relations: usize,
}

pub(crate) fn schema_graph(model: &OntologyModel) -> SchemaGraph {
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
    let mut relation_of_edge = Vec::new();
    for (index, relation) in model.relations.iter().enumerate() {
        let from = graph.index_of(&relation.from_kind);
        let to = graph.index_of(&relation.to_kind);
        if let (Some(from), Some(to)) = (from, to)
            && graph.add_relationship_edge(from, to, relation_label(relation), String::new())
        {
            relation_of_edge.push(index);
        }
    }
    let undrawn_relations = model.relations.len().saturating_sub(relation_of_edge.len());
    SchemaGraph {
        graph,
        relation_of_edge,
        undrawn_relations,
    }
}

fn node_label(node: &KindNode) -> String {
    format!(
        "{}\n{} resources",
        friendly_kind(&node.kind),
        count(node.resources)
    )
}

pub(crate) fn relation_label(relation: &KindRelation) -> String {
    format!("{} · {}", relation.relation, count(relation.count))
}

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

pub(crate) fn relations_of(model: &OntologyModel, kind: &str) -> Vec<usize> {
    model
        .relations
        .iter()
        .enumerate()
        .filter(|(_, relation)| relation.from_kind == kind || relation.to_kind == kind)
        .map(|(index, _)| index)
        .collect()
}

pub(crate) fn kind_title(node: &KindNode) -> String {
    format!(
        "{} · {} resources",
        friendly_kind(&node.kind),
        count(node.resources)
    )
}

pub(crate) fn relation_title(relation: &KindRelation) -> String {
    format!(
        "{} — {} → {}",
        friendly_kind(&relation.from_kind),
        relation.relation,
        friendly_kind(&relation.to_kind)
    )
}

pub(crate) fn relation_sources(relation: &KindRelation) -> Vec<String> {
    relation
        .by_source
        .iter()
        .map(|(source, total)| format!("{} · {}", source_words(source), count(*total)))
        .collect()
}

pub(crate) fn relation_choice(relation: &KindRelation, kind: &str) -> String {
    if relation.from_kind == kind {
        format!("→ {}", friendly_kind(&relation.to_kind))
    } else {
        format!("← {}", friendly_kind(&relation.from_kind))
    }
}

pub(crate) fn pair_lines(sample: Option<&RelationSample>) -> Vec<String> {
    sample.map_or_else(Vec::new, |sample| {
        sample
            .pairs
            .iter()
            .map(|(from, to)| format!("{} → {}", from.id, to.id))
            .collect()
    })
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExploreDecision {
    Open,
    NotLoaded,
}

pub(crate) fn explore_decision(has_target: bool) -> ExploreDecision {
    if has_target {
        ExploreDecision::Open
    } else {
        ExploreDecision::NotLoaded
    }
}

pub(crate) const NOT_LOADED_NOTE: &str =
    "Not in the loaded inventory — clear filters to explore it";

pub(crate) fn list_note(shown: usize, total: usize, noun: &str) -> Option<String> {
    (shown < total).then(|| format!("{} of {} {noun}", count(shown), count(total)))
}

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
        let graph = graph_of(&model(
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

    fn graph_of(model: &OntologyModel) -> DagGraph {
        schema_graph(model).graph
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
        let graph = graph_of(&model(
            &[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model")],
            &[("AWS::EC2::Subnet", 2), ("AWS::EC2::Vpc", 1)],
        ));
        let accents: Vec<u32> = graph.nodes().iter().map(|node| node.accent()).collect();
        assert_eq!(accents.len(), 2);
        assert_eq!(accents.first(), accents.get(1));
    }

    #[test]
    fn given_relations_when_graphed_then_one_labelled_edge_per_relation_and_self_loops_kept() {
        let graph = graph_of(&model(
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
        let graph = graph_of(&model(&[], &[("AWS::EC2::Subnet", 1234)]));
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

    fn relation_model(relations: &[(&str, &str, &str, usize)]) -> OntologyModel {
        let mut kinds: Vec<KindNode> = Vec::new();
        for (from, _, to, _) in relations {
            for kind in [from, to] {
                if !kinds.iter().any(|node| node.kind == *kind) {
                    kinds.push(KindNode {
                        kind: kind.to_string(),
                        service: service_name(kind),
                        resources: 1,
                    });
                }
            }
        }
        let relations = relations
            .iter()
            .map(|(from, relation, to, count)| KindRelation {
                from_kind: from.to_string(),
                relation: relation.to_string(),
                to_kind: to.to_string(),
                count: *count,
                by_source: Vec::new(),
            })
            .collect();
        OntologyModel {
            kinds,
            relations,
            edges_scanned: 1,
            truncated: false,
            stopped_after_secs: None,
        }
    }

    fn service_name(kind: &str) -> String {
        kind.split("::").nth(1).unwrap_or("").to_string()
    }

    #[test]
    fn given_relation_selected_when_a_refresh_re_sorts_it_then_the_same_relation_stays_selected() {
        let first = relation_model(&[
            ("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", 9),
            ("AWS::S3::Bucket", "ENCRYPTED_BY", "AWS::EC2::Vpc", 5),
            ("AWS::EC2::Subnet", "USES", "AWS::S3::Bucket", 3),
        ]);
        let mut screen = OntologyScreen {
            model: Some(first),
            selection: Selection {
                kind: Some("AWS::EC2::Subnet".to_string()),
                relation: Some((
                    "AWS::EC2::Subnet".to_string(),
                    "USES".to_string(),
                    "AWS::S3::Bucket".to_string(),
                )),
            },
            ..OntologyScreen::default()
        };
        screen.model = Some(relation_model(&[
            ("AWS::EC2::Subnet", "USES", "AWS::S3::Bucket", 30),
            ("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", 9),
            ("AWS::S3::Bucket", "ENCRYPTED_BY", "AWS::EC2::Vpc", 5),
        ]));
        screen.prune_selection();
        let selected = screen
            .model
            .as_ref()
            .and_then(|model| selected_relation(model, &screen.selection));
        assert_eq!(
            selected.map(|relation| relation.relation.as_str()),
            Some("USES")
        );
        assert_eq!(selected.map(|relation| relation.count), Some(30));
        assert_eq!(
            screen.selection.kind.as_deref(),
            Some("AWS::EC2::Subnet"),
            "the selected kind survives the refresh"
        );
    }

    #[test]
    fn given_two_relations_when_one_is_selected_then_only_that_row_reads_as_selected() {
        let model = relation_model(&[
            ("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", 4),
            ("AWS::EC2::Subnet", "USES", "AWS::S3::Bucket", 2),
        ]);
        let selection = Selection {
            kind: Some("AWS::EC2::Subnet".to_string()),
            relation: Some((
                "AWS::EC2::Subnet".to_string(),
                "USES".to_string(),
                "AWS::S3::Bucket".to_string(),
            )),
        };
        let flags: Vec<bool> = model
            .relations
            .iter()
            .map(|relation| is_selected(relation, &selection))
            .collect();
        assert_eq!(flags, vec![false, true]);
    }

    #[test]
    fn given_relation_selected_when_the_read_no_longer_holds_it_then_only_the_relation_clears() {
        let mut screen = OntologyScreen {
            model: Some(relation_model(&[(
                "AWS::EC2::Subnet",
                "IN_VPC",
                "AWS::EC2::Vpc",
                4,
            )])),
            selection: Selection {
                kind: Some("AWS::EC2::Subnet".to_string()),
                relation: Some((
                    "AWS::EC2::Subnet".to_string(),
                    "USES".to_string(),
                    "AWS::S3::Bucket".to_string(),
                )),
            },
            ..OntologyScreen::default()
        };
        screen.prune_selection();
        assert_eq!(screen.selection.relation, None);
        assert_eq!(screen.selection.kind.as_deref(), Some("AWS::EC2::Subnet"));
    }

    #[test]
    fn given_a_shrinking_database_when_kinds_disappear_then_their_kind_and_relation_selection_clear()
     {
        let mut screen = OntologyScreen {
            model: Some(relation_model(&[(
                "AWS::S3::Bucket",
                "ENCRYPTED_BY",
                "AWS::EC2::Vpc",
                2,
            )])),
            selection: Selection {
                kind: Some("AWS::S3::Bucket".to_string()),
                relation: Some((
                    "AWS::S3::Bucket".to_string(),
                    "ENCRYPTED_BY".to_string(),
                    "AWS::EC2::Vpc".to_string(),
                )),
            },
            ..OntologyScreen::default()
        };
        screen.model = Some(relation_model(&[(
            "AWS::EC2::Subnet",
            "IN_VPC",
            "AWS::EC2::Vpc",
            1,
        )]));
        screen.prune_selection();
        assert_eq!(screen.selection, Selection::default());
    }

    #[test]
    fn given_a_populated_schema_map_when_reset_session_then_it_is_back_to_not_loaded() {
        let mut screen = OntologyScreen {
            requested: true,
            refresh_pending: false,
            find_query: String::new(),
            loading: true,
            model: Some(relation_model(&[(
                "AWS::EC2::Subnet",
                "IN_VPC",
                "AWS::EC2::Vpc",
                1,
            )])),
            samples: Vec::new(),
            error: Some(String::from("failed")),
            selection: Selection {
                kind: Some("AWS::EC2::Subnet".to_string()),
                relation: None,
            },
            find_matches: vec![String::from("AWS::EC2::Subnet")],
            find_cursor: 1,
            targets: vec![None],
        };
        screen.reset_session();
        assert!(!screen.requested);
        assert!(!screen.loading);
        assert!(screen.model.is_none());
        assert!(screen.error.is_none());
        assert_eq!(screen.selection, Selection::default());
        assert!(screen.find_matches.is_empty());
        assert_eq!(screen.find_cursor, 0);
        assert!(screen.targets.is_empty());
    }

    #[test]
    fn given_a_scan_stopped_by_the_time_budget_when_status_read_then_seconds_are_named() {
        let mut stopped = relation_model(&[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", 1)]);
        stopped.truncated = true;
        stopped.stopped_after_secs = Some(20);
        assert!(status_text(&stopped).ends_with(" · scan stopped after 20 s"));
    }

    #[test]
    fn given_more_relation_types_than_the_canvas_holds_when_graphed_then_the_rest_are_counted_undrawn()
     {
        let relations: Vec<(&str, String, &str, usize)> = (0..4_001)
            .map(|index| ("AWS::EC2::Subnet", format!("R{index}"), "AWS::EC2::Vpc", 1))
            .collect();
        let owned: Vec<(&str, &str, &str, usize)> = relations
            .iter()
            .map(|(from, relation, to, count)| (*from, relation.as_str(), *to, *count))
            .collect();
        let schema = schema_graph(&relation_model(&owned));
        assert_eq!(schema.graph.edges().len(), 4_000);
        assert_eq!(schema.relation_of_edge.len(), 4_000);
        assert_eq!(schema.undrawn_relations, 1);
        assert_eq!(schema.relation_of_edge.last().copied(), Some(3_999));
    }

    #[test]
    fn given_palette_colour_when_packed_then_hex_round_trips() {
        let colour = badge_colour("AWS::EC2::Subnet");
        assert_eq!(packed(colour), packed(badge_colour("AWS::EC2::Vpc")));
        assert_eq!(packed(badge_colour("")), 0x7d8696);
    }
}
