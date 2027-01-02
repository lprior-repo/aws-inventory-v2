#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "aih01/support.rs"]
mod support;

use inventory_assessment::history::{
    h01::{Change, Comparability, Completeness, Snapshot},
    h03::ConfigurationSnapshot,
    h04::{
        ComparableRevisionPair, RelationshipRevision, compare_revision_pair, publish_revision_pair,
    },
};
use inventory_core::{
    catalog::runtime::{RelationTargetMode, RuntimeCatalog},
    inventory::{
        Edge, EdgeSource, EpochMillis, Observation, ReferenceComponent, ReferenceTarget,
        ReferenceTargetInput, ResourceId, ScopeOutcome, UnresolvedReference,
    },
    record::FieldId,
};
use inventory_fleet_core::Partition;
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
};

type TestResult = Result<(), Box<dyn Error>>;
type FixtureResult = Result<(RuntimeCatalog<'static>, [Observation; 2]), Box<dyn Error>>;

fn fixture() -> FixtureResult {
    Ok((
        support::catalog()?,
        [
            support::observation("source", &[])?,
            support::observation("target", &[])?,
        ],
    ))
}

fn edge(observations: &[Observation; 2], from: usize, to: usize) -> Result<Edge, Box<dyn Error>> {
    let source = observations
        .get(from)
        .ok_or("source observation index is out of range")?;
    let target = observations
        .get(to)
        .ok_or("target observation index is out of range")?;
    Ok(Edge {
        from: source.key().clone(),
        to: target.key().clone(),
        relation: inventory_core::inventory::Relation::parse("attached-to")?,
        source: EdgeSource::Model,
    })
}

fn unresolved(edge: &Edge) -> Result<UnresolvedReference, Box<dyn Error>> {
    let alternate = inventory_core::inventory::Kind::parse("AWS::EC2::NetworkInterface")?;
    let target = ReferenceTarget::typed(ReferenceTargetInput {
        account: edge.to.account.clone(),
        region: edge.to.region.clone(),
        kind: edge.to.kind.clone(),
        path: Vec::new(),
        value: ResourceId::parse(edge.to.id.as_str())?,
        mode: RelationTargetMode::CanonicalId,
    })?
    .with_candidate_kinds(vec![edge.to.kind.clone(), alternate])?
    .with_components(vec![ReferenceComponent {
        mode: RelationTargetMode::SelectedFields,
        path: vec![FieldId::new(1)?].into_boxed_slice(),
        value: ResourceId::parse("target-field")?,
    }])?;
    Ok(UnresolvedReference {
        from: edge.from.clone(),
        relation: edge.relation.clone(),
        source: edge.source,
        target,
    })
}

fn snapshot<'a>(
    catalog: &RuntimeCatalog<'_>,
    observations: &'a [Observation],
    edges: &'a [Edge],
    outcome: ScopeOutcome,
    edge_completeness: Completeness,
) -> Result<Snapshot<'a>, Box<dyn Error>> {
    support::snapshot(
        Partition::Aws,
        catalog,
        BTreeSet::from([support::scope()?]),
        outcome,
        observations,
        edges,
        if outcome == ScopeOutcome::Complete {
            Completeness::Complete
        } else {
            Completeness::Partial
        },
        BTreeMap::new(),
        edge_completeness,
    )
}

fn revision<'snapshot, 'observations, 'catalog>(
    snapshot: &'snapshot Snapshot<'observations>,
    timestamp: i64,
    unresolved: &'snapshot [UnresolvedReference],
    catalog: &'snapshot RuntimeCatalog<'catalog>,
) -> Result<RelationshipRevision<'snapshot, 'observations, 'catalog>, Box<dyn Error>> {
    Ok(RelationshipRevision::new(
        ConfigurationSnapshot {
            snapshot,
            captured_at: EpochMillis::new(timestamp)?,
            tags: &[],
            catalog,
        },
        unresolved,
    ))
}

fn compare(
    prior: &Snapshot<'_>,
    prior_time: i64,
    prior_refs: &[UnresolvedReference],
    current: &Snapshot<'_>,
    current_time: i64,
    current_refs: &[UnresolvedReference],
    catalog: &RuntimeCatalog<'_>,
) -> Result<ComparableRevisionPair, Box<dyn Error>> {
    Ok(compare_revision_pair(
        revision(prior, prior_time, prior_refs, catalog)?,
        revision(current, current_time, current_refs, catalog)?,
    )?)
}

#[test]
fn integrated_consumer_adds_new_dependency_and_keeps_reversed_edge_distinct() -> TestResult {
    let (catalog, observations) = fixture()?;
    let forward = edge(&observations, 0, 1)?;
    let reverse = edge(&observations, 1, 0)?;
    let empty_edges: [Edge; 0] = [];
    let forward_edges = [forward.clone()];
    let reverse_edges = [reverse.clone()];
    let absent = snapshot(
        &catalog,
        &observations,
        &empty_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let present = snapshot(
        &catalog,
        &observations,
        &forward_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let reversed = snapshot(
        &catalog,
        &observations,
        &reverse_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let refs: [UnresolvedReference; 0] = [];
    let added = compare(&absent, 100, &refs, &present, 200, &refs, &catalog)?;
    assert_added_relationship(&added, &forward)?;
    let reversed_result = compare(&present, 200, &refs, &reversed, 300, &refs, &catalog)?;
    assert_reversal(&reversed_result, &forward, &reverse)
}

fn assert_added_relationship(pair: &ComparableRevisionPair, edge: &Edge) -> TestResult {
    assert_eq!(pair.relationships.comparability, Comparability::Comparable);
    let added = pair
        .relationships
        .edges
        .first()
        .ok_or("missing added relationship")?;
    assert_eq!(added.change, Change::Added(edge.clone()));
    assert!(!added.evidence.base.edge_present);
    assert_eq!(
        added.evidence.base.edge_completeness,
        Completeness::Complete
    );
    assert_eq!(added.evidence.base.source_scopes.len(), 1);
    let source_scope = added
        .evidence
        .base
        .source_scopes
        .first()
        .ok_or("missing selected scope evidence")?;
    assert_eq!(source_scope.outcome, ScopeOutcome::Complete);
    assert!(added.evidence.head.edge_present);
    Ok(())
}

fn assert_reversal(pair: &ComparableRevisionPair, forward: &Edge, reverse: &Edge) -> TestResult {
    assert_eq!(pair.relationships.edges.len(), 2);
    let removed = pair
        .relationships
        .edges
        .iter()
        .find(|change| change.change == Change::Removed(forward.clone()))
        .ok_or("reversed edge lost the prior direction")?;
    assert!(removed.evidence.base.edge_present);
    assert!(!removed.evidence.head.edge_present);
    assert_eq!(
        removed.evidence.head.edge_completeness,
        Completeness::Complete
    );
    assert_eq!(
        removed
            .evidence
            .head
            .source_scopes
            .first()
            .map(|scope| scope.outcome),
        Some(ScopeOutcome::Complete)
    );
    let added = pair
        .relationships
        .edges
        .iter()
        .find(|change| change.change == Change::Added(reverse.clone()))
        .ok_or("reversal did not add the reverse direction")?;
    assert!(!added.evidence.base.edge_present);
    assert!(added.evidence.head.edge_present);
    Ok(())
}

#[test]
fn unresolved_candidate_is_preserved_then_cleared_and_exact_addition_recovers() -> TestResult {
    let (catalog, observations) = fixture()?;
    let dependency = edge(&observations, 0, 1)?;
    let empty_edges: [Edge; 0] = [];
    let present_edges = [dependency.clone()];
    let absent = snapshot(
        &catalog,
        &observations,
        &empty_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let present = snapshot(
        &catalog,
        &observations,
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let no_refs: [UnresolvedReference; 0] = [];
    let candidate = [unresolved(&dependency)?];
    assert_unresolved_recovery(
        &catalog,
        &dependency,
        &absent,
        &present,
        &no_refs,
        &candidate,
    )
}

fn assert_unresolved_recovery(
    catalog: &RuntimeCatalog<'_>,
    edge: &Edge,
    absent: &Snapshot<'_>,
    present: &Snapshot<'_>,
    no_refs: &[UnresolvedReference],
    candidate: &[UnresolvedReference],
) -> TestResult {
    let accepted = compare(absent, 100, no_refs, present, 200, no_refs, catalog)?;
    assert_added_relationship(&accepted, edge)?;
    let adverse = compare(present, 200, no_refs, absent, 300, candidate, catalog)?;
    let uncertain = adverse
        .relationships
        .edges
        .first()
        .ok_or("missing uncertain removal")?;
    assert_eq!(uncertain.change, Change::UncertainRemoval(edge.clone()));
    assert_eq!(uncertain.evidence.head.unresolved_candidates.len(), 1);
    let preserved = adverse
        .relationships
        .head_unresolved
        .first()
        .ok_or("missing preserved unresolved endpoint")?;
    let candidate_ref = candidate.first().ok_or("missing candidate fixture")?;
    assert_eq!(preserved.from, candidate_ref.from);
    assert_eq!(preserved.relation, candidate_ref.relation);
    assert_eq!(preserved.source, candidate_ref.source);
    assert_eq!(preserved.target.account, *candidate_ref.target.account());
    assert_eq!(preserved.target.region, *candidate_ref.target.region());
    assert_eq!(preserved.target.kind, *candidate_ref.target.kind());
    assert_eq!(preserved.target.value, *candidate_ref.target.value());
    assert_eq!(preserved.target.mode, candidate_ref.target.mode());
    assert_eq!(
        preserved.target.candidate_kinds.as_slice(),
        candidate_ref.target.candidate_kinds()
    );
    assert_eq!(
        preserved.target.path.as_slice(),
        candidate_ref.target.path()
    );
    assert_eq!(
        preserved.target.components.len(),
        candidate_ref.target.components().len()
    );
    let source_component = candidate_ref
        .target
        .components()
        .first()
        .ok_or("missing typed target component")?;
    let copied_component = preserved
        .target
        .components
        .first()
        .ok_or("missing preserved target component")?;
    assert_eq!(copied_component.mode, source_component.mode);
    assert_eq!(
        copied_component.path.as_slice(),
        source_component.path.as_ref()
    );
    assert_eq!(copied_component.value, source_component.value);
    assert_clear_and_recover(
        catalog, edge, absent, present, &accepted, candidate, no_refs,
    )
}

fn assert_clear_and_recover(
    catalog: &RuntimeCatalog<'_>,
    edge: &Edge,
    absent: &Snapshot<'_>,
    present: &Snapshot<'_>,
    accepted: &ComparableRevisionPair,
    candidate: &[UnresolvedReference],
    no_refs: &[UnresolvedReference],
) -> TestResult {
    let cleared = compare(absent, 300, candidate, absent, 400, no_refs, catalog)?;
    assert!(cleared.relationships.edges.is_empty());
    assert_eq!(cleared.relationships.base_unresolved.len(), 1);
    assert!(cleared.relationships.head_unresolved.is_empty());
    let recovered = compare(absent, 400, no_refs, present, 500, no_refs, catalog)?;
    assert_eq!(recovered.relationships.edges, accepted.relationships.edges);
    let repeated = compare(present, 500, no_refs, present, 600, no_refs, catalog)?;
    assert!(repeated.relationships.edges.is_empty());
    assert!(repeated.relationships.base_unresolved.is_empty());
    assert!(repeated.relationships.head_unresolved.is_empty());
    assert_added_relationship(accepted, edge)
}

#[test]
fn partial_absence_is_uncertain_and_rejected_publication_clears_then_recovers() -> TestResult {
    let (catalog, observations) = fixture()?;
    let dependency = edge(&observations, 0, 1)?;
    let present_edges = [dependency.clone()];
    let no_edges: [Edge; 0] = [];
    let present = snapshot(
        &catalog,
        &observations,
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let partial = snapshot(
        &catalog,
        &observations,
        &no_edges,
        ScopeOutcome::Partial,
        Completeness::Partial,
    )?;
    let refs: [UnresolvedReference; 0] = [];
    assert_partial_and_publication(&catalog, &dependency, &present, &partial, &refs)
}

fn assert_partial_and_publication(
    catalog: &RuntimeCatalog<'_>,
    edge: &Edge,
    present: &Snapshot<'_>,
    partial: &Snapshot<'_>,
    refs: &[UnresolvedReference],
) -> TestResult {
    let result = compare(present, 100, refs, partial, 200, refs, catalog)?;
    let uncertain = result
        .relationships
        .edges
        .first()
        .ok_or("missing partial removal")?;
    assert_eq!(uncertain.change, Change::UncertainRemoval(edge.clone()));
    assert_eq!(
        uncertain.evidence.head.edge_completeness,
        Completeness::Partial
    );
    let scope = uncertain
        .evidence
        .head
        .source_scopes
        .first()
        .ok_or("missing partial scope evidence")?;
    assert_eq!(scope.outcome, ScopeOutcome::Partial);
    let mut published = Some(result);
    assert!(
        publish_revision_pair(
            revision(present, 300, refs, catalog)?,
            revision(present, 200, refs, catalog)?,
            &mut published,
        )
        .is_err()
    );
    assert!(published.is_none());
    publish_revision_pair(
        revision(present, 300, refs, catalog)?,
        revision(present, 400, refs, catalog)?,
        &mut published,
    )?;
    let recovered = published.ok_or("recovered comparison was not published")?;
    assert!(recovered.relationships.edges.is_empty());
    assert!(recovered.relationships.base_unresolved.is_empty());
    Ok(())
}
