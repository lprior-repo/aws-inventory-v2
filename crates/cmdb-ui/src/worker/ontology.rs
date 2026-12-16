//! The ontology tab's one bounded read of stored relationships.

use super::WorkerEvent;
use super::WorkerState;
use crate::ontology::model::{MAX_EDGES_SCANNED, RelationSample, fold_ontology};
use inventory_read::model::MAX_PAGE_LIMIT;
use std::collections::BTreeMap;

/// Real endpoint pairs kept per relation type for the side panel.
const PAIRS_PER_RELATION: usize = 10;

type Triple = (String, String, String);

/// Reads stored relationships in batches on the worker thread, folds them into
/// the schema model and keeps a few real pairs per relation. The scan stops
/// one edge past the cap, which is enough for the fold to report truncation.
pub(super) async fn ontology_pass(
    state: &WorkerState,
    kind_counts: &[(String, usize)],
) -> WorkerEvent {
    let mut snapshot = match state.database.snapshot().await {
        Ok(snapshot) => snapshot,
        Err(error) => return failed(&format!("Couldn't read relationships · {error}")),
    };
    let mut edges = Vec::new();
    let mut pairs: BTreeMap<Triple, Vec<(String, String)>> = BTreeMap::new();
    let read = snapshot
        .visit_edges(MAX_PAGE_LIMIT, |edge| {
            if edges.len() > MAX_EDGES_SCANNED {
                return false;
            }
            let triple = (
                edge.from.kind.clone(),
                edge.relation.clone(),
                edge.to.kind.clone(),
            );
            edges.push((
                triple.0.clone(),
                triple.1.clone(),
                triple.2.clone(),
                edge.provenance.clone(),
            ));
            let sample = pairs.entry(triple).or_default();
            if sample.len() < PAIRS_PER_RELATION {
                sample.push((edge.from.id.clone(), edge.to.id.clone()));
            }
            true
        })
        .await;
    if let Err(error) = snapshot.finish().await {
        tracing::debug!(error = %error, "CMDB ontology snapshot did not finish cleanly");
    }
    if let Err(error) = read {
        return failed(&format!("Couldn't read relationships · {error}"));
    }
    let model = fold_ontology(edges.into_iter(), kind_counts, MAX_EDGES_SCANNED);
    let samples = pairs
        .into_iter()
        .map(|((from_kind, relation, to_kind), pairs)| RelationSample {
            from_kind,
            relation,
            to_kind,
            pairs,
        })
        .collect();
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
