//! Kind-level fold of stored relationships: one node per resource kind, one
//! edge per relation type between two kinds, with counts.

use std::collections::BTreeMap;
use std::time::Duration;

/// Most stored edges one schema pass reads before it stops and says so.
pub(crate) const MAX_EDGES_SCANNED: usize = 200_000;

/// Wall-clock budget for one schema pass. The pass stops at the first edge that
/// arrives after the budget is spent, and says so.
pub(crate) const SCAN_BUDGET: Duration = Duration::from_secs(20);

/// One resource kind on the schema map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct KindNode {
    pub kind: String,
    pub service: String,
    pub resources: usize,
}

/// One relation type between two kinds, with how many edges carry it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct KindRelation {
    pub from_kind: String,
    pub relation: String,
    pub to_kind: String,
    pub count: usize,
    /// Counts per edge source, most common first.
    pub by_source: Vec<(String, usize)>,
}

/// The folded schema: every kind, every relation type, and whether the scan
/// stopped before the end of the edges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OntologyModel {
    pub kinds: Vec<KindNode>,
    pub relations: Vec<KindRelation>,
    pub edges_scanned: usize,
    pub truncated: bool,
    /// Whole seconds the pass ran before the time budget stopped it; `None` when
    /// the edge cap, or the end of the edges, ended the pass.
    pub stopped_after_secs: Option<u64>,
}

/// A few real endpoint pairs of one relation type, for the side panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RelationSample {
    pub from_kind: String,
    pub relation: String,
    pub to_kind: String,
    /// `(from, to)` endpoints in scan order, with their full identity.
    pub pairs: Vec<(inventory_read::model::GraphNode, inventory_read::model::GraphNode)>,
}

/// A relation type: `(from_kind, relation, to_kind)`.
type RelationKey = (String, String, String);
/// Edges carrying one relation type: their total, and their count per source.
type SourceCounts = (usize, BTreeMap<String, usize>);

/// Kind-level counts built one edge at a time, so a pass never holds its edges.
/// Memory grows with the kinds and relation types seen, not with the edges read.
#[derive(Debug, Default)]
pub(crate) struct SchemaFold {
    kinds: BTreeMap<String, usize>,
    triples: BTreeMap<RelationKey, SourceCounts>,
    edges_scanned: usize,
}

impl SchemaFold {
    /// Starts a fold with resources per kind; a kind with resources or in a
    /// relation appears once.
    pub(crate) fn new(kind_counts: &[(String, usize)]) -> Self {
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for (kind, resources) in kind_counts {
            let total = kinds.entry(kind.clone()).or_insert(0);
            *total = total.saturating_add(*resources);
        }
        Self {
            kinds,
            triples: BTreeMap::new(),
            edges_scanned: 0,
        }
    }

    /// Edges folded so far.
    pub(crate) fn edges_scanned(&self) -> usize {
        self.edges_scanned
    }

    /// Counts one stored edge.
    pub(crate) fn add(&mut self, from: &str, relation: &str, to: &str, source: &str) {
        self.edges_scanned = self.edges_scanned.saturating_add(1);
        for kind in [from, to] {
            if !self.kinds.contains_key(kind) {
                self.kinds.insert(kind.to_owned(), 0);
            }
        }
        let key = (from.to_owned(), relation.to_owned(), to.to_owned());
        let (count, sources) = self.triples.entry(key).or_default();
        *count = count.saturating_add(1);
        let by_source = sources.entry(source.to_owned()).or_insert(0);
        *by_source = by_source.saturating_add(1);
    }

    /// The finished model. `truncated` says the pass stopped before the last edge;
    /// `stopped_after_secs` is set when the time budget was the reason.
    pub(crate) fn finish(self, truncated: bool, stopped_after_secs: Option<u64>) -> OntologyModel {
        let mut relations: Vec<KindRelation> = self
            .triples
            .into_iter()
            .map(|((from_kind, relation, to_kind), (count, sources))| {
                let mut by_source: Vec<(String, usize)> = sources.into_iter().collect();
                by_source.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                KindRelation {
                    from_kind,
                    relation,
                    to_kind,
                    count,
                    by_source,
                }
            })
            .collect();
        relations.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| a.from_kind.cmp(&b.from_kind))
                .then_with(|| a.relation.cmp(&b.relation))
                .then_with(|| a.to_kind.cmp(&b.to_kind))
        });

        let kinds = self
            .kinds
            .into_iter()
            .map(|(kind, resources)| KindNode {
                service: service_of(&kind).to_string(),
                kind,
                resources,
            })
            .collect();

        OntologyModel {
            kinds,
            relations,
            edges_scanned: self.edges_scanned,
            truncated: truncated || stopped_after_secs.is_some(),
            stopped_after_secs,
        }
    }
}

/// Folds `(from_kind, relation, to_kind, source)` edges into kind-level counts.
/// The scan stops after `cap` edges and sets `truncated` when more edges followed.
pub(crate) fn fold_ontology(
    edges: impl Iterator<Item = (String, String, String, String)>,
    kind_counts: &[(String, usize)],
    cap: usize,
) -> OntologyModel {
    let mut fold = SchemaFold::new(kind_counts);
    let mut truncated = false;
    for (from, relation, to, source) in edges {
        if fold.edges_scanned() >= cap {
            truncated = true;
            break;
        }
        fold.add(&from, &relation, &to, &source);
    }
    fold.finish(truncated, None)
}

/// The service part of an `AWS::<Service>::<Type>` kind, or of an
/// `AWS::ApiOnly::<Service>::<Type>` kind as the estate map reads it; empty for any
/// other shape.
fn service_of(kind: &str) -> &str {
    match kind.strip_prefix("AWS::ApiOnly::") {
        Some(rest) => rest.split("::").next().unwrap_or(""),
        None => kind.split("::").nth(1).unwrap_or(""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(
        from: &str,
        relation: &str,
        to: &str,
        source: &str,
    ) -> (String, String, String, String) {
        (from.into(), relation.into(), to.into(), source.into())
    }

    #[test]
    fn given_no_edges_and_no_kinds_when_folded_then_model_is_empty() {
        let model = fold_ontology(std::iter::empty(), &[], MAX_EDGES_SCANNED);
        assert!(model.kinds.is_empty());
        assert!(model.relations.is_empty());
        assert_eq!(model.edges_scanned, 0);
        assert!(!model.truncated);
        assert_eq!(model.stopped_after_secs, None);
    }

    #[test]
    fn given_repeated_triples_when_folded_then_counts_per_triple_and_per_source() {
        let edges = vec![
            edge("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model"),
            edge("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model"),
            edge(
                "AWS::EC2::Subnet",
                "IN_VPC",
                "AWS::EC2::Vpc",
                "inferred-exact",
            ),
        ];
        let model = fold_ontology(edges.into_iter(), &[], MAX_EDGES_SCANNED);
        assert_eq!(model.relations.len(), 1);
        let relation = &model.relations[0];
        assert_eq!(relation.count, 3);
        assert_eq!(
            relation.by_source,
            vec![("model".to_string(), 2), ("inferred-exact".to_string(), 1)]
        );
        assert_eq!(model.edges_scanned, 3);
    }

    #[test]
    fn given_kind_with_resources_and_no_relations_when_folded_then_kind_still_appears() {
        let counts = vec![("AWS::S3::Bucket".to_string(), 4)];
        let model = fold_ontology(std::iter::empty(), &counts, MAX_EDGES_SCANNED);
        assert_eq!(model.kinds.len(), 1);
        let kind = &model.kinds[0];
        assert_eq!(kind.kind, "AWS::S3::Bucket");
        assert_eq!(kind.service, "S3");
        assert_eq!(kind.resources, 4);
    }

    #[test]
    fn given_relation_to_unlisted_kind_when_folded_then_kind_appears_with_no_resources() {
        let edges = vec![edge("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model")];
        let model = fold_ontology(edges.into_iter(), &[], MAX_EDGES_SCANNED);
        let names: Vec<&str> = model.kinds.iter().map(|kind| kind.kind.as_str()).collect();
        assert_eq!(names, vec!["AWS::EC2::Subnet", "AWS::EC2::Vpc"]);
        assert!(model.kinds.iter().all(|kind| kind.resources == 0));
    }

    #[test]
    fn given_more_edges_than_cap_when_folded_then_scan_stops_and_truncated_is_set() {
        let edges = (0..5).map(|_| edge("A::B::C", "R", "A::B::D", "model"));
        let model = fold_ontology(edges, &[], 3);
        assert_eq!(model.edges_scanned, 3);
        assert!(model.truncated);
        assert_eq!(model.stopped_after_secs, None);
        assert_eq!(model.relations[0].count, 3);
    }

    #[test]
    fn given_exactly_cap_edges_when_folded_then_not_truncated() {
        let edges = (0..3).map(|_| edge("A::B::C", "R", "A::B::D", "model"));
        let model = fold_ontology(edges, &[], 3);
        assert_eq!(model.edges_scanned, 3);
        assert!(!model.truncated);
    }

    #[test]
    fn given_edges_folded_one_at_a_time_when_finished_then_same_model_as_folding_a_list() {
        let counts = vec![("AWS::EC2::Subnet".to_string(), 2)];
        let rows = [
            edge("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model"),
            edge("AWS::EC2::Vpc", "OWNS", "AWS::EC2::Subnet", "model"),
        ];
        let mut fold = SchemaFold::new(&counts);
        for (from, relation, to, source) in &rows {
            fold.add(from, relation, to, source);
        }
        assert_eq!(fold.edges_scanned(), 2);
        let incremental = fold.finish(false, None);
        let whole = fold_ontology(rows.into_iter(), &counts, MAX_EDGES_SCANNED);
        assert_eq!(incremental, whole);
    }

    #[test]
    fn given_time_budget_stop_when_finished_then_model_says_how_long_the_pass_ran() {
        let mut fold = SchemaFold::new(&[]);
        fold.add("A::B::C", "R", "A::B::D", "model");
        let model = fold.finish(false, Some(20));
        assert!(model.truncated);
        assert_eq!(model.stopped_after_secs, Some(20));
        assert_eq!(model.edges_scanned, 1);
    }

    #[test]
    fn given_self_relation_when_folded_then_kept_as_one_kind_and_one_edge() {
        let edges = vec![edge(
            "AWS::EC2::Instance",
            "PARENT",
            "AWS::EC2::Instance",
            "model",
        )];
        let model = fold_ontology(edges.into_iter(), &[], MAX_EDGES_SCANNED);
        assert_eq!(model.kinds.len(), 1);
        assert_eq!(model.relations.len(), 1);
        assert_eq!(model.relations[0].from_kind, model.relations[0].to_kind);
    }

    #[test]
    fn given_same_input_in_any_order_when_folded_then_output_is_deterministic() {
        let counts = vec![
            ("AWS::EC2::Subnet".to_string(), 2),
            ("AWS::EC2::Vpc".to_string(), 1),
        ];
        let forward = vec![
            edge("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model"),
            edge("AWS::EC2::Vpc", "OWNS", "AWS::EC2::Subnet", "model"),
            edge("AWS::EC2::Subnet", "IN_VPC", "AWS::EC2::Vpc", "model"),
        ];
        let mut backward = forward.clone();
        backward.reverse();
        let first = fold_ontology(forward.into_iter(), &counts, MAX_EDGES_SCANNED);
        let second = fold_ontology(backward.into_iter(), &counts, MAX_EDGES_SCANNED);
        assert_eq!(first.relations, second.relations);
        assert_eq!(first.kinds, second.kinds);
        assert_eq!(first.relations[0].count, 2);
    }

    #[test]
    fn given_kinds_with_names_that_are_not_aws_shaped_when_folded_then_service_is_empty() {
        let counts = vec![("Odd".to_string(), 1)];
        let model = fold_ontology(std::iter::empty(), &counts, MAX_EDGES_SCANNED);
        assert_eq!(model.kinds[0].service, "");
    }

    #[test]
    fn given_an_api_only_kind_when_folded_then_service_is_the_aws_service() {
        let counts = vec![("AWS::ApiOnly::Bedrock::Agent".to_string(), 1)];
        let model = fold_ontology(std::iter::empty(), &counts, MAX_EDGES_SCANNED);
        let service = model.kinds.first().map(|kind| kind.service.as_str());
        assert_eq!(service, Some("Bedrock"));
    }
}
