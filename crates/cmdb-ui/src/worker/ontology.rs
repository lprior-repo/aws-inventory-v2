//! The ontology tab's one bounded read of stored relationships.

use super::WorkerEvent;
use super::WorkerState;
use crate::ontology::model::{MAX_EDGES_SCANNED, RelationSample, fold_ontology};
use inventory_read::model::{GraphEdge, MAX_PAGE_LIMIT};
use std::collections::BTreeMap;

/// Real endpoint pairs kept per relation type for the side panel.
const PAIRS_PER_RELATION: usize = 10;

type Triple = (String, String, String);
/// `(from_kind, relation, to_kind, source)` as the fold reads it.
type Scanned = (String, String, String, String);

/// Collects stored edges up to `cap`, keeping a few real pairs per relation.
/// One edge past the cap is kept as well, so the fold can report truncation;
/// it adds no pair, and the next edge stops the read.
pub(super) struct EdgeScan {
    cap: usize,
    edges: Vec<Scanned>,
    pairs: BTreeMap<Triple, Vec<(String, String)>>,
}

impl EdgeScan {
    pub(super) fn new(cap: usize) -> Self {
        Self {
            cap,
            edges: Vec::new(),
            pairs: BTreeMap::new(),
        }
    }

    /// Takes one edge. Returns `false` to stop the read once the cap and the edge past it are held.
    pub(super) fn accept(&mut self, edge: &GraphEdge) -> bool {
        if self.edges.len() > self.cap {
            return false;
        }
        let within = self.edges.len() < self.cap;
        let triple = (
            edge.from.kind.clone(),
            edge.relation.clone(),
            edge.to.kind.clone(),
        );
        self.edges.push((
            triple.0.clone(),
            triple.1.clone(),
            triple.2.clone(),
            edge.provenance.clone(),
        ));
        if within {
            let sample = self.pairs.entry(triple).or_default();
            if sample.len() < PAIRS_PER_RELATION {
                sample.push((edge.from.id.clone(), edge.to.id.clone()));
            }
        }
        true
    }

    pub(super) fn into_parts(self) -> (Vec<Scanned>, Vec<RelationSample>) {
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
        (self.edges, samples)
    }
}

/// Reads stored relationships in batches on the worker thread, folds them into
/// the schema model and keeps a few real pairs per relation.
pub(super) async fn ontology_pass(
    state: &WorkerState,
    kind_counts: &[(String, usize)],
) -> WorkerEvent {
    let mut snapshot = match state.database.snapshot().await {
        Ok(snapshot) => snapshot,
        Err(error) => return failed(&format!("Couldn't read relationships · {error}")),
    };
    let mut scan = EdgeScan::new(MAX_EDGES_SCANNED);
    let read = snapshot
        .visit_edges(MAX_PAGE_LIMIT, |edge| scan.accept(edge))
        .await;
    if let Err(error) = snapshot.finish().await {
        tracing::debug!(error = %error, "CMDB ontology snapshot did not finish cleanly");
    }
    if let Err(error) = read {
        return failed(&format!("Couldn't read relationships · {error}"));
    }
    let (edges, samples) = scan.into_parts();
    let model = fold_ontology(edges.into_iter(), kind_counts, MAX_EDGES_SCANNED);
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
    fn given_more_edges_than_the_cap_when_scanned_then_fold_reports_truncation_and_status_names_the_cap()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut scan = EdgeScan::new(MAX_EDGES_SCANNED);
        let mut accepted = 0_usize;
        for index in 0..MAX_EDGES_SCANNED.saturating_add(5) {
            if !scan.accept(&edge(index)) {
                break;
            }
            accepted = accepted.saturating_add(1);
        }
        assert_eq!(accepted, MAX_EDGES_SCANNED.saturating_add(1));
        let (edges, samples) = scan.into_parts();
        let model = fold_ontology(edges.into_iter(), &[], MAX_EDGES_SCANNED);
        assert!(model.truncated);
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
        let mut scan = EdgeScan::new(3);
        for index in 0..3 {
            assert!(scan.accept(&edge(index)));
        }
        let (edges, _) = scan.into_parts();
        let model = fold_ontology(edges.into_iter(), &[], 3);
        assert!(!model.truncated);
        assert_eq!(model.edges_scanned, 3);
    }
}
