use crate::dag::graph::{DagGraph, NodeKind};
use crate::data::Row;
use crate::ontology::model::{
    InventoryDetails, KindDetails, KindNode, KindRelation, MAX_EDGES_SCANNED, OntologyModel,
    RelationSample,
};
use crate::table::badge_colour;
use cmdb_ui::explore::source_words;
use cmdb_ui::naming::{grouped, write_friendly_kind};
use inventory_relationships::neighborhood::{Neighborhood, View};
use makepad_widgets::Vec4f;

pub(crate) const ACCOUNT_SCOPE: &str = "scope:account";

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
    selection.relation.as_ref()?;
    model
        .relations
        .iter()
        .find(|relation| is_selected(relation, selection))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum KindPanel {
    #[default]
    Connections,
    Members,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReturnPoint {
    pub selection: Selection,
    pub page: usize,
    pub query: String,
    pub panel: KindPanel,
}

#[derive(Debug, Default)]
pub(crate) struct OntologyScreen {
    pub requested: bool,
    pub refresh_pending: bool,
    pub loading: bool,
    pub model: Option<std::sync::Arc<OntologyModel>>,
    pub details: InventoryDetails,
    pub samples: Vec<RelationSample>,
    pub error: Option<String>,
    pub selection: Selection,
    pub find_query: String,
    pub find_matches: Vec<String>,
    pub find_cursor: usize,
    pub targets: Vec<Option<Row>>,
    pub destinations: Vec<Option<Row>>,
    pub directory: Option<(
        std::sync::Arc<Vec<Row>>,
        inventory_relationships::topology::Directory,
    )>,
    pub return_selection: Option<ReturnPoint>,
    pub panel: KindPanel,
    pub tag_filter: Option<String>,
    pub view: View,
    pub relation_page: usize,
    pub resource_page: usize,
    pub resource_query: String,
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
    if model.edges_scanned == 0 && !model.truncated {
        return String::from("No relationships recorded yet");
    }
    let mut text = format!(
        "{} · {} · {} scanned",
        cmdb_ui::naming::items(model.kinds.len(), "type", "types"),
        cmdb_ui::naming::items(
            model.relations.len(),
            "relationship type",
            "relationship types"
        ),
        cmdb_ui::naming::items(model.edges_scanned, "relationship", "relationships"),
    );
    if model.truncated {
        match model.stopped_after_secs {
            Some(seconds) => text.push_str(&format!(" · scan stopped after {seconds} s")),
            None if model.edges_scanned >= MAX_EDGES_SCANNED => {
                text.push_str(" · scan stopped at ");
                text.push_str(&count(MAX_EDGES_SCANNED));
            }
            None => text.push_str(" · scan incomplete"),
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

pub(crate) fn schema_graph(model: &OntologyModel, details: &InventoryDetails) -> SchemaGraph {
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
            node_label(node, &kind_details(details, &node.kind)),
            accent,
        );
    }
    let mut relation_of_edge = Vec::new();
    for (index, relation) in model.relations.iter().enumerate() {
        let from = graph.index_of(&relation.from_kind);
        let to = graph.index_of(&relation.to_kind);
        if let (Some(present_from), Some(present_to)) = (from, to)
            && graph.add_relationship_edge(
                present_from,
                present_to,
                relation_label(relation),
                String::new(),
            )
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

pub(crate) fn centered_schema(
    model: &OntologyModel,
    center: &KindNode,
    accounts: &std::collections::BTreeSet<&str>,
    directory: Option<&inventory_relationships::topology::Directory>,
    details: &InventoryDetails,
) -> SchemaGraph {
    let neighborhood = Neighborhood::of(model, center);
    let mut graph = DagGraph::default();
    graph.set_grid_layout(true);
    if let Some(label) = account_scope_label(accounts) {
        graph.add_node_styled(NodeKind::Other, ACCOUNT_SCOPE, label, 0x81aaff);
    }
    for node in neighborhood
        .neighbors
        .iter()
        .copied()
        .chain(std::iter::once(center))
    {
        let caption = centered_caption(node, center, directory, details);
        graph.add_node_styled(
            NodeKind::Other,
            &node.kind,
            caption,
            packed(badge_colour(&node.kind)),
        );
    }
    graph.center_kind(&center.kind);
    let relation_of_edge = draw_relations(&mut graph, &neighborhood);
    let undrawn_relations = neighborhood
        .relations
        .len()
        .saturating_sub(relation_of_edge.len());
    if let Some((from, to)) = graph.index_of(ACCOUNT_SCOPE).zip(graph.kind_center()) {
        graph.add_relationship_edge(from, to, "Contains".to_owned(), String::new());
    }
    SchemaGraph {
        graph,
        relation_of_edge,
        undrawn_relations,
    }
}

fn account_scope_label(accounts: &std::collections::BTreeSet<&str>) -> Option<String> {
    let first = accounts.first()?;
    if accounts.len() == 1 {
        Some(format!("Account scope\n{first}"))
    } else {
        Some(format!("Account scope\n{} accounts", count(accounts.len())))
    }
}

fn centered_caption(
    node: &KindNode,
    center: &KindNode,
    directory: Option<&inventory_relationships::topology::Directory>,
    details: &InventoryDetails,
) -> String {
    let linked = directory
        .map(|index| index.linked(&center.kind, &node.kind))
        .filter(|members| !members.is_empty() && members.len() < node.resources);
    let Some(members) = linked else {
        return node_label(node, &kind_details(details, &node.kind));
    };
    with_counts(
        format!(
            "{}\n{} of {} linked",
            friendly_kind(&node.kind),
            count(members.len()),
            count(node.resources)
        ),
        kind_details(details, &node.kind),
    )
}

fn draw_relations<'a>(graph: &mut DagGraph, neighborhood: &Neighborhood<'a>) -> Vec<usize> {
    let mut relation_of_edge = Vec::new();
    for (index, relation) in &neighborhood.relations {
        let endpoints = graph
            .index_of(&relation.from_kind)
            .zip(graph.index_of(&relation.to_kind));
        let Some((from, to)) = endpoints else {
            continue;
        };
        let label = format!(
            "{} · {}",
            link_caption(&relation.relation),
            count(relation.count)
        );
        if graph.add_relationship_edge(from, to, label, String::new()) {
            relation_of_edge.push(*index);
        }
    }
    relation_of_edge
}

pub(crate) fn link_caption(relation: &str) -> String {
    match relation {
        "ASSUMES_ROLE" => "Assumes role".into(),
        "ATTACHED_TO" => "Attached to".into(),
        "PERMISSIONS_BOUNDARY_FOR" => "Boundary for".into(),
        "POLICY_OF" => "Inline policy".into(),
        "HAS_ROLE" => "Has role".into(),
        "USES_EXECUTION_ROLE" => "Execution role".into(),
        "USES_TASK_ROLE" => "Task role".into(),
        "SUBSCRIPTION_PRINCIPAL" => "Principal".into(),
        "DECLARES_TRUST" => "Declares trust".into(),
        "ASSIGNS_PERMISSION_SET" => "Assigns permission set".into(),
        "ASSIGNED_TO_ACCOUNT" => "Assigned to account".into(),
        _ => {
            let words = relation.replace('_', " ").to_ascii_lowercase();
            let mut chars = words.chars();
            chars.next().map_or_else(String::new, |c| {
                format!("{}{}", c.to_uppercase(), chars.as_str())
            })
        }
    }
}

fn kind_details(details: &InventoryDetails, kind: &str) -> KindDetails {
    match details.get(kind) {
        Some(details) => *details,
        None => KindDetails::default(),
    }
}

pub(crate) fn with_counts(mut text: String, details: KindDetails) -> String {
    for (total, label) in [
        (details.metadata, "Metadata"),
        (details.unclassified, "Unclassified"),
        (details.unreadable, "Unreadable"),
        (details.hidden, "Hidden"),
    ] {
        if total > 0 {
            text.push_str(&format!(" · {label}: {}", count(total)));
        }
    }
    text
}

fn node_label(node: &KindNode, details: &KindDetails) -> String {
    format!(
        "{}\n{}",
        friendly_kind(&node.kind),
        node_caption(node, details)
    )
}

fn node_caption(node: &KindNode, details: &KindDetails) -> String {
    if node.resources > 0 {
        return with_counts(member_count(node), *details);
    }
    if details.metadata > 0 {
        return format!("Metadata · {}", count(details.metadata));
    }
    if details.unclassified > 0 {
        return format!("Unclassified · {}", count(details.unclassified));
    }
    if details.unreadable > 0 {
        return format!("Unreadable · {}", count(details.unreadable));
    }
    if details.hidden > 0 {
        return "Hidden by name filter".to_owned();
    }
    "Relationship only".to_owned()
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

fn member_count(node: &KindNode) -> String {
    format!(
        "{} {}",
        count(node.resources),
        kind_member_noun(&node.kind, node.resources)
    )
}

pub(crate) fn kind_title(node: &KindNode, details: KindDetails) -> String {
    let mut title = friendly_kind(&node.kind);
    if node.resources > 0 {
        title.push_str(" · ");
        title.push_str(&member_count(node));
    } else if details == KindDetails::default() {
        title.push_str(" · Relationship only");
    }
    for (total, one, many) in [
        (details.metadata, "metadata record", "metadata records"),
        (
            details.unclassified,
            "unclassified item",
            "unclassified items",
        ),
        (
            details.unreadable,
            "unreadable record",
            "unreadable records",
        ),
        (
            details.hidden,
            "hidden by name filter",
            "hidden by name filter",
        ),
    ] {
        if total > 0 {
            title.push('\n');
            title.push_str(&cmdb_ui::naming::items(total, one, many));
        }
    }
    title
}

fn kind_member_noun(kind: &str, total: usize) -> &'static str {
    if kind.starts_with(inventory_relationships::tags::TAG_KIND_PREFIX) {
        if total == 1 { "member" } else { "members" }
    } else {
        resource_noun(total)
    }
}

pub(crate) fn resource_noun(total: usize) -> &'static str {
    if total == 1 { "resource" } else { "resources" }
}

pub(crate) fn relation_count_unit(tag_membership: bool) -> &'static str {
    if tag_membership {
        "RESOURCE MEMBERSHIPS"
    } else {
        "RELATIONSHIPS"
    }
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
    sample_pairs(sample)
        .into_iter()
        .map(|(from, to)| format!("{} → {}", from.id, to.id))
        .collect()
}

pub(crate) fn sample_pairs(
    sample: Option<&RelationSample>,
) -> Vec<&(
    inventory_read::model::GraphNode,
    inventory_read::model::GraphNode,
)> {
    let Some(present_sample) = sample else {
        return Vec::new();
    };
    let mut seen = std::collections::BTreeSet::new();
    present_sample
        .pairs
        .iter()
        .filter(|(from, to)| {
            seen.insert((
                from.account.as_str(),
                from.region.as_str(),
                from.kind.as_str(),
                from.id.as_str(),
                to.account.as_str(),
                to.region.as_str(),
                to.kind.as_str(),
                to.id.as_str(),
            ))
        })
        .collect()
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
        schema_graph(model, &InventoryDetails::new()).graph
    }

    fn model(edges: &[(&str, &str, &str, &str)], counts: &[(&str, usize)]) -> OntologyModel {
        let edges_iter = edges.iter().map(|(from, relation, to, source)| {
            (
                from.to_string(),
                relation.to_string(),
                to.to_string(),
                source.to_string(),
            )
        });
        let inner_counts: Vec<(String, usize)> = counts
            .iter()
            .map(|(kind, resources)| (kind.to_string(), *resources))
            .collect();
        fold_ontology(edges_iter, &inner_counts, MAX_EDGES_SCANNED)
    }

    #[test]
    fn given_no_relationships_when_status_read_then_calm_empty_state() {
        let empty = model(&[], &[("AWS::EC2::Vpc", 3)]);
        assert_eq!(status_text(&empty), "No relationships recorded yet");
    }

    #[test]
    fn given_truncated_empty_scan_when_status_read_then_incomplete_scan_is_visible() {
        let mut stopped = model(&[], &[("AWS::EC2::Vpc", 3)]);
        stopped.truncated = true;
        stopped.stopped_after_secs = Some(1);
        assert_eq!(
            status_text(&stopped),
            "1 type · 0 relationship types · 0 relationships scanned · scan stopped after 1 s"
        );
        stopped.stopped_after_secs = None;
        assert_eq!(
            status_text(&stopped),
            "1 type · 0 relationship types · 0 relationships scanned · scan incomplete"
        );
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
            "2 types · 1 relationship type · 8,819 relationships scanned"
        );
    }

    #[test]
    fn given_truncated_scan_when_status_read_then_cap_is_said_in_words() {
        let mut capped = model(
            &[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model")],
            &[],
        );
        capped.truncated = true;
        assert_eq!(
            status_text(&capped),
            "2 types · 1 relationship type · 1 relationship scanned · scan incomplete"
        );
        capped.edges_scanned = MAX_EDGES_SCANNED;
        assert_eq!(
            status_text(&capped),
            "2 types · 1 relationship type · 200,000 relationships scanned · scan stopped at 200,000"
        );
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
    fn given_one_resource_when_kind_title_is_built_then_resource_is_singular() {
        let node = KindNode {
            kind: "AWS::EC2::Subnet".to_owned(),
            service: "EC2".to_owned(),
            resources: 1,
        };
        assert_eq!(
            kind_title(&node, KindDetails::default()),
            "EC2 · Subnet · 1 resource"
        );
    }

    #[test]
    fn given_one_shared_tag_member_when_kind_title_is_built_then_membership_is_clear() {
        let node = KindNode {
            kind: "Tag · Project=demo".to_owned(),
            service: "Tags".to_owned(),
            resources: 1,
        };
        assert_eq!(
            kind_title(&node, KindDetails::default()),
            "Tag · Project=demo · 1 member"
        );
    }

    #[test]
    fn given_tag_and_relationship_rows_when_formatted_then_the_unit_is_named_once() {
        assert_eq!(relation_count_unit(true), "RESOURCE MEMBERSHIPS");
        assert_eq!(relation_count_unit(false), "RELATIONSHIPS");
    }

    #[test]
    fn given_repeated_sample_pairs_when_rendered_then_member_arns_appear_once() {
        let node = inventory_read::model::GraphNode {
            account: "account".to_owned(),
            region: "region".to_owned(),
            kind: "AWS::EC2::Instance".to_owned(),
            id: "arn:aws:ec2:region:account:instance/example".to_owned(),
        };
        let tag = inventory_read::model::GraphNode {
            account: String::new(),
            region: String::new(),
            kind: "Tag · Project=demo".to_owned(),
            id: "Project=demo".to_owned(),
        };
        let sample = RelationSample {
            from_kind: node.kind.clone(),
            relation: "has tag".to_owned(),
            to_kind: tag.kind.clone(),
            pairs: vec![(node.clone(), tag.clone()), (node, tag)],
        };
        assert_eq!(
            pair_lines(Some(&sample)),
            vec!["arn:aws:ec2:region:account:instance/example → Project=demo"]
        );
        assert_eq!(sample_pairs(Some(&sample)).len(), 1);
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

    use inventory_assessment::evidence::estate::EstateRecord;

    fn account_records(
        lambda: &str,
        version: &str,
        iam: &str,
        kms: &str,
        key: &str,
    ) -> Vec<EstateRecord> {
        use inventory_assessment::evidence::estate::{EstateDisposition::*, EstateReason};

        [
            (lambda, Deployed, 1),
            (version, Excluded, 2_560),
            (iam, Excluded, 22),
            (kms, Excluded, 14),
            (key, Deployed, 8),
            (key, Excluded, 6),
            ("Unknown", Unknown, 1),
            ("Unreadable", Unreadable, 2),
            ("NotConnected", Excluded, 3),
        ]
        .into_iter()
        .flat_map(|(kind, disposition, total)| {
            (0..total).map(move |id| EstateRecord {
                account: "111111111111".into(),
                region: "us-east-1".into(),
                kind: kind.to_owned(),
                id: format!("awsi-bench-{disposition:?}-{id}"),
                disposition,
                reason: EstateReason::RuleExcluded,
                exclusion: None,
                evidence: Default::default(),
            })
        })
        .collect()
    }

    fn account_caption<'a>(graph: &'a DagGraph, kind: &str) -> Option<&'a str> {
        graph
            .index_of(kind)
            .and_then(|i| graph.node(i))
            .and_then(|node| node.label().split_once('\n'))
            .map(|(_, count)| count)
    }

    #[test]
    fn account_counts_use_classified_records_not_relationships_or_sample_sizes()
    -> Result<(), &'static str> {
        use crate::data::RecordClass;
        use crate::ontology::model::inventory_by_kind;
        let lambda = "AWS::Lambda::Function";
        let version = "AWS::Lambda::Version";
        let iam = "AWS::ApiOnly::IAMPolicyVersion";
        let kms = "AWS::ApiOnly::KMSKeyPolicy";
        let key = "AWS::KMS::Key";
        let records = account_records(lambda, version, iam, kms, key);
        let (counts, details) = inventory_by_kind(&records, RecordClass::All);
        let edges = [
            version,
            version,
            iam,
            kms,
            key,
            "Unknown",
            "Unreadable",
            "External",
        ]
        .into_iter()
        .map(|kind| (kind.into(), "USES".into(), lambda.into(), "catalog".into()));
        let model = fold_ontology(edges, &counts, MAX_EDGES_SCANNED);
        let schema = schema_graph(&model, &details);
        let caption = |kind: &str| account_caption(&schema.graph, kind);
        assert_eq!(caption(lambda), Some("1 resource"));
        assert_eq!(caption(version), Some("Metadata · 2,560"));
        assert_eq!(caption(iam), Some("Metadata · 22"));
        assert_eq!(caption(kms), Some("Metadata · 14"));
        assert_eq!(caption(key), Some("8 resources · Metadata: 6"));
        assert_eq!(caption("External"), Some("Relationship only"));
        assert_eq!(caption("Unknown"), Some("Unclassified · 1"));
        assert_eq!(caption("Unreadable"), Some("Unreadable · 2"));
        assert_eq!(caption("NotConnected"), None);
        assert_eq!(schema.graph.edges().len(), 7);

        let center = model
            .kinds
            .iter()
            .find(|node| node.kind == lambda)
            .ok_or("missing center in recorded fixture")?;
        let centered = centered_schema(
            &model,
            center,
            &std::collections::BTreeSet::new(),
            None,
            &details,
        );
        for kind in [
            lambda,
            version,
            iam,
            kms,
            key,
            "External",
            "Unknown",
            "Unreadable",
        ] {
            let centered_caption = account_caption(&centered.graph, kind);
            assert_eq!(centered_caption, caption(kind), "{kind}");
        }

        assert_filtered_account(&records, version, lambda)
    }

    fn assert_filtered_account(
        records: &[EstateRecord],
        version: &str,
        lambda: &str,
    ) -> Result<(), &'static str> {
        use crate::data::RecordClass;
        use crate::ontology::model::inventory_by_kind;

        let (visible, next_details) = inventory_by_kind(records, RecordClass::WithoutBenchmarks);
        assert!(visible.is_empty());
        let filtered = fold_ontology(
            [(
                version.into(),
                "VERSION_OF".into(),
                lambda.into(),
                "catalog".into(),
            )]
            .into_iter(),
            &visible,
            MAX_EDGES_SCANNED,
        );
        let graph = schema_graph(&filtered, &next_details).graph;
        assert!(
            graph
                .index_of(lambda)
                .and_then(|i| graph.node(i))
                .is_some_and(|node| node.label().ends_with("\nHidden by name filter"))
        );
        let next_center = filtered
            .kinds
            .iter()
            .find(|node| node.kind == lambda)
            .ok_or("missing center in filtered fixture")?;
        let next_centered = centered_schema(
            &filtered,
            next_center,
            &std::collections::BTreeSet::new(),
            None,
            &next_details,
        );
        assert!(
            next_centered
                .graph
                .index_of(lambda)
                .and_then(|i| next_centered.graph.node(i))
                .is_some_and(|node| node.label().ends_with("\nHidden by name filter"))
        );
        Ok(())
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
            model: Some(model(&[], &[("AWS::EC2::Subnet", 1)]).into()),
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
        for kind in relations.iter().flat_map(|(from, _, to, _)| [from, to]) {
            if !kinds.iter().any(|node| node.kind == *kind) {
                kinds.push(KindNode {
                    kind: kind.to_string(),
                    service: service_name(kind),
                    resources: 1,
                });
            }
        }
        let inner_relations = relations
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
            relations: inner_relations,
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
            model: Some(first.into()),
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
        screen.model = Some(
            relation_model(&[
                ("AWS::EC2::Subnet", "USES", "AWS::S3::Bucket", 30),
                ("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", 9),
                ("AWS::S3::Bucket", "ENCRYPTED_BY", "AWS::EC2::Vpc", 5),
            ])
            .into(),
        );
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
            model: Some(
                relation_model(&[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", 4)]).into(),
            ),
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
            model: Some(
                relation_model(&[("AWS::S3::Bucket", "ENCRYPTED_BY", "AWS::EC2::Vpc", 2)]).into(),
            ),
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
        screen.model =
            Some(relation_model(&[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", 1)]).into());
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
            model: Some(
                relation_model(&[("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", 1)]).into(),
            ),
            samples: Vec::new(),
            error: Some(String::from("failed")),
            selection: Selection {
                kind: Some("AWS::EC2::Subnet".to_string()),
                relation: None,
            },
            find_matches: vec![String::from("AWS::EC2::Subnet")],
            find_cursor: 1,
            targets: vec![None],
            ..OntologyScreen::default()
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
        let schema = schema_graph(&relation_model(&owned), &InventoryDetails::new());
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
