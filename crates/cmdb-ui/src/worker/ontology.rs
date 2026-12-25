//! The ontology tab's one bounded read of stored relationships.

use super::WorkerEvent;
use super::WorkerSource;
use super::WorkerState;
use crate::ontology::model::{
    MAX_EDGES_SCANNED, OntologyModel, RelationSample, SCAN_BUDGET, SchemaFold, fold_ontology,
};
use inventory_read::model::{GraphEdge, GraphNode, MAX_PAGE_LIMIT};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Real endpoint pairs kept per relation type for the side panel.
const PAIRS_PER_RELATION: usize = 10;

type Triple = (String, String, String);

/// Folds stored edges as they arrive, up to `cap` edges and `budget` of time, keeping a
/// few real pairs per relation. Nothing else is held: the edges are never buffered.
pub(super) struct EdgeScan {
    cap: usize,
    budget: Duration,
    fold: SchemaFold,
    pairs: BTreeMap<Triple, Vec<(GraphNode, GraphNode)>>,
    truncated: bool,
    stopped_after_secs: Option<u64>,
}

impl EdgeScan {
    pub(super) fn new(kind_counts: &[(String, usize)], cap: usize, budget: Duration) -> Self {
        Self {
            cap,
            budget,
            fold: SchemaFold::new(kind_counts),
            pairs: BTreeMap::new(),
            truncated: false,
            stopped_after_secs: None,
        }
    }

    /// Folds one edge. `elapsed` is the time since the pass started. Returns `false`
    /// to stop the read, once the edge cap or the time budget is reached; the edge
    /// that stops it is not folded, and `truncated` says so.
    pub(super) fn accept(&mut self, edge: &GraphEdge, elapsed: Duration) -> bool {
        if self.fold.edges_scanned() >= self.cap {
            self.truncated = true;
            return false;
        }
        if let Some(seconds) = budget_stop(elapsed, self.budget) {
            self.truncated = true;
            self.stopped_after_secs = Some(seconds);
            return false;
        }
        self.fold.add(
            &edge.from.kind,
            &edge.relation,
            &edge.to.kind,
            &edge.provenance,
        );
        let sample = self
            .pairs
            .entry((
                edge.from.kind.clone(),
                edge.relation.clone(),
                edge.to.kind.clone(),
            ))
            .or_default();
        if sample.len() < PAIRS_PER_RELATION {
            sample.push((edge.from.clone(), edge.to.clone()));
        }
        true
    }

    pub(super) fn into_parts(self) -> (OntologyModel, Vec<RelationSample>) {
        let model = self.fold.finish(self.truncated, self.stopped_after_secs);
        let samples = self
            .pairs
            .into_iter()
            .map(|((from_kind, relation, to_kind), pairs)| RelationSample {
                from_kind,
                relation,
                to_kind,
                pairs,
            })
            .collect();
        (model, samples)
    }
}

/// Whole seconds to report once `elapsed` has reached `budget`; `None` while it holds.
fn budget_stop(elapsed: Duration, budget: Duration) -> Option<u64> {
    (elapsed >= budget).then_some(elapsed.as_secs())
}

/// Reads stored relationships in batches on the worker thread, folds them into
/// the schema model and keeps a few real pairs per relation.
pub(super) async fn ontology_pass(
    state: &WorkerState,
    kind_counts: &[(String, usize)],
) -> WorkerEvent {
    let WorkerSource::Database(source) = &state.source else {
        return failed(super::portable::ONTOLOGY_UNAVAILABLE);
    };
    let mut snapshot = match source.database.snapshot().await {
        Ok(snapshot) => snapshot,
        Err(error) => return failed(&format!("Couldn't read relationships · {error}")),
    };
    let started = Instant::now();
    let mut scan = EdgeScan::new(kind_counts, MAX_EDGES_SCANNED, SCAN_BUDGET);
    let read = snapshot
        .visit_edges(MAX_PAGE_LIMIT, |edge| scan.accept(edge, started.elapsed()))
        .await;
    if let Err(error) = snapshot.finish().await {
        tracing::debug!(error = %error, "CMDB ontology snapshot did not finish cleanly");
    }
    if let Err(error) = read {
        return failed(&format!("Couldn't read relationships · {error}"));
    }
    let (model, samples) = scan.into_parts();
    WorkerEvent::Ontology {
        model,
        samples,
        error: None,
    }
}

fn failed(message: &str) -> WorkerEvent {
    WorkerEvent::Ontology {
        model: fold_ontology(std::iter::empty(), &[], 0),
        samples: Vec::new(),
        error: Some(message.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ontology::ui::status_text;
    use inventory_read::model::GraphNode;

    fn node(kind: &str, id: String) -> GraphNode {
        GraphNode {
            account: "111111111111".to_owned(),
            region: "us-east-1".to_owned(),
            kind: kind.to_owned(),
            id,
        }
    }

    fn edge(index: usize) -> GraphEdge {
        GraphEdge {
            from: node("AWS::EC2::Subnet", format!("subnet-{index}")),
            to: node("AWS::EC2::Vpc", "vpc-1".to_owned()),
            relation: "IN_VPC".to_owned(),
            provenance: "model".to_owned(),
        }
    }

    #[test]
    fn given_more_edges_than_the_cap_when_scanned_then_scan_stops_at_the_cap_and_status_names_it()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scan = EdgeScan::new(&[], MAX_EDGES_SCANNED, SCAN_BUDGET);
        let mut accepted = 0_usize;
        for index in 0..MAX_EDGES_SCANNED.saturating_add(5) {
            if !scan.accept(&edge(index), Duration::ZERO) {
                break;
            }
            accepted = accepted.saturating_add(1);
        }
        assert_eq!(accepted, MAX_EDGES_SCANNED);
        let (model, samples) = scan.into_parts();
        assert!(model.truncated);
        assert_eq!(model.stopped_after_secs, None);
        assert_eq!(model.edges_scanned, MAX_EDGES_SCANNED);
        assert!(status_text(&model).ends_with(" · scan stopped at 200,000"));
        let Some(sample) = samples.first() else {
            return Err("no relation sample was kept".into());
        };
        assert_eq!(sample.pairs.len(), PAIRS_PER_RELATION);
        Ok(())
    }

    #[test]
    fn given_edges_within_the_cap_when_scanned_then_nothing_is_truncated() {
        let mut scan = EdgeScan::new(&[], 3, SCAN_BUDGET);
        for index in 0..3 {
            assert!(scan.accept(&edge(index), Duration::from_secs(1)));
        }
        let (model, _) = scan.into_parts();
        assert!(!model.truncated);
        assert_eq!(model.edges_scanned, 3);
    }

    #[test]
    fn given_the_time_budget_spent_when_next_edge_arrives_then_scan_stops_and_status_names_the_seconds()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scan = EdgeScan::new(&[], MAX_EDGES_SCANNED, SCAN_BUDGET);
        assert!(scan.accept(&edge(0), Duration::from_secs(19)));
        assert!(!scan.accept(&edge(1), Duration::from_secs(20)));
        let (model, _) = scan.into_parts();
        assert!(model.truncated);
        assert_eq!(model.stopped_after_secs, Some(20));
        assert_eq!(model.edges_scanned, 1);
        if !status_text(&model).ends_with(" · scan stopped after 20 s") {
            return Err(format!("status was {}", status_text(&model)).into());
        }
        Ok(())
    }

    #[test]
    fn given_elapsed_below_the_budget_when_checked_then_the_scan_continues() {
        assert_eq!(
            budget_stop(Duration::from_millis(19_999), SCAN_BUDGET),
            None
        );
        assert_eq!(budget_stop(SCAN_BUDGET, SCAN_BUDGET), Some(20));
    }
}
