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

use inventory_assessment::history::h01::{Change, Comparability, Completeness};
use inventory_assessment::history::h04::{RelationshipChange, compare_relationship_revisions};
use inventory_core::catalog::runtime::{RelationTargetMode, RuntimeCatalog};
use inventory_core::inventory::{
    Edge, EdgeSource, Observation, ReferenceComponent, ReferenceTarget, ReferenceTargetInput,
    ResourceId, ScopeOutcome, UnresolvedReference,
};
use inventory_core::record::FieldId;
use inventory_fleet_core::Partition;
use std::collections::{BTreeMap, BTreeSet};
use support::{catalog, observation, scope, snapshot};

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Fixture {
    catalog: RuntimeCatalog<'static>,
    observations: [Observation; 2],
    selected_scope: inventory_core::inventory::ScopeKey,
}

impl Fixture {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            catalog: catalog()?,
            observations: [observation("source", &[])?, observation("target", &[])?],
            selected_scope: scope()?,
        })
    }

    fn edge(&self, from: usize, to: usize) -> Result<Edge, Box<dyn std::error::Error>> {
        let inner_from = self
            .observations
            .get(from)
            .ok_or("source observation index out of range")?;
        let inner_to = self
            .observations
            .get(to)
            .ok_or("target observation index out of range")?;
        Ok(Edge {
            from: inner_from.key().clone(),
            to: inner_to.key().clone(),
            relation: inventory_core::inventory::Relation::parse("attached-to")?,
            source: EdgeSource::Model,
        })
    }

    fn snapshot<'a>(
        &'a self,
        edges: &'a [Edge],
        outcome: ScopeOutcome,
        edge_completeness: Completeness,
    ) -> Result<inventory_assessment::history::h01::Snapshot<'a>, Box<dyn std::error::Error>> {
        self.snapshot_with_scopes(
            edges,
            outcome,
            edge_completeness,
            BTreeSet::from([self.selected_scope.clone()]),
        )
    }

    fn snapshot_with_scopes<'a>(
        &'a self,
        edges: &'a [Edge],
        outcome: ScopeOutcome,
        edge_completeness: Completeness,
        selected_scopes: BTreeSet<inventory_core::inventory::ScopeKey>,
    ) -> Result<inventory_assessment::history::h01::Snapshot<'a>, Box<dyn std::error::Error>> {
        snapshot(
            Partition::Aws,
            &self.catalog,
            selected_scopes,
            outcome,
            &self.observations,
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

    fn additional_emitting_scope(
        &self,
    ) -> Result<inventory_core::inventory::ScopeKey, Box<dyn std::error::Error>> {
        let Some(source_observation) = self.observations.first() else {
            return Err("source observation fixture was empty".into());
        };
        let source_kind = &source_observation.key().kind;
        for plan in self.catalog.plans() {
            if plan.effective_emission(None)
                == inventory_core::catalog::runtime::Emission::EmitMetadata
                && plan
                    .resource_emissions()
                    .iter()
                    .any(|emission| emission.emits_kind(source_kind))
                && plan.branches().is_empty()
            {
                let candidate = inventory_core::inventory::ScopeKey::new(
                    self.selected_scope.account().clone(),
                    self.selected_scope.region().clone(),
                    inventory_core::inventory::ServiceId::parse(plan.service_name())?,
                    inventory_core::inventory::OperationId::parse(plan.operation_name())?,
                    None,
                )?;
                if candidate != self.selected_scope {
                    return Ok(candidate);
                }
            }
            for branch in plan.branches() {
                if plan.effective_emission(Some(branch))
                    != inventory_core::catalog::runtime::Emission::EmitMetadata
                    || !plan
                        .resource_emissions()
                        .iter()
                        .any(|emission| emission.emits_kind(source_kind))
                {
                    continue;
                }
                let candidate = inventory_core::inventory::ScopeKey::new(
                    self.selected_scope.account().clone(),
                    self.selected_scope.region().clone(),
                    inventory_core::inventory::ServiceId::parse(plan.service_name())?,
                    inventory_core::inventory::OperationId::parse(plan.operation_name())?,
                    None,
                )?
                .with_branch(branch.discriminator.clone())?;
                if candidate != self.selected_scope {
                    return Ok(candidate);
                }
            }
        }
        Err("catalog has no second source-emitting scope for the fixture kind".into())
    }

    fn edge_to_unselected_target_kind(&self) -> Result<Edge, Box<dyn std::error::Error>> {
        let mut edge = self.edge(0, 1)?;
        edge.to.kind = inventory_core::inventory::Kind::parse("AWS::S3::Bucket")?;
        Ok(edge)
    }

    fn unresolved_by_selected_fields(
        &self,
        edge: &Edge,
    ) -> Result<UnresolvedReference, Box<dyn std::error::Error>> {
        let target = ReferenceTarget::typed(ReferenceTargetInput {
            account: edge.to.account.clone(),
            region: edge.to.region.clone(),
            kind: edge.to.kind.clone(),
            path: vec![FieldId::new(1)?],
            value: ResourceId::parse("selected-target")?,
            mode: RelationTargetMode::SelectedFields,
        })?;
        Ok(UnresolvedReference {
            from: edge.from.clone(),
            relation: edge.relation.clone(),
            source: edge.source,
            target,
        })
    }

    fn unresolved(
        &self,
        edge: &Edge,
        candidate_kind: &str,
        canonical_id: &str,
    ) -> Result<UnresolvedReference, Box<dyn std::error::Error>> {
        let target_kind = inventory_core::inventory::Kind::parse(candidate_kind)?;
        let target = ReferenceTarget::typed(ReferenceTargetInput {
            account: edge.to.account.clone(),
            region: edge.to.region.clone(),
            kind: edge.to.kind.clone(),
            path: Vec::new(),
            value: ResourceId::parse(canonical_id)?,
            mode: RelationTargetMode::CanonicalId,
        })?
        .with_candidate_kinds(vec![edge.to.kind.clone(), target_kind])?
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

    fn compare_history<U: AsRef<[UnresolvedReference]>>(
        &self,
        snapshots: &[inventory_assessment::history::h01::Snapshot<'_>],
        unresolved: &[U],
    ) -> Result<
        Vec<inventory_assessment::history::h04::RelationshipComparison>,
        inventory_assessment::history::h04::RelationshipHistoryError,
    > {
        inventory_assessment::history::h04::compare_relationship_history(
            snapshots,
            unresolved,
            &self.catalog,
        )
    }

    fn compare(
        &self,
        base: &inventory_assessment::history::h01::Snapshot<'_>,
        base_unresolved: &[UnresolvedReference],
        head: &inventory_assessment::history::h01::Snapshot<'_>,
        head_unresolved: &[UnresolvedReference],
    ) -> inventory_assessment::history::h04::RelationshipComparison {
        compare_relationship_revisions(
            base,
            base_unresolved,
            head,
            head_unresolved,
            &self.catalog,
            &self.catalog,
        )
    }
}

#[test]
fn relationship_history_rejects_mismatched_evidence_without_partial_history() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let edges = [edge];
    let snapshot = fixture.snapshot(&edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let snapshots = [snapshot.clone(), snapshot];
    let unresolved = [Vec::new()];
    let result = fixture.compare_history(&snapshots, &unresolved);
    assert!(matches!(
        result,
        Err(inventory_assessment::history::h04::RelationshipHistoryError::EvidenceCountMismatch)
    ));
    Ok(())
}

#[test]
fn relationship_history_rejects_snapshot_over_limit() -> TestResult {
    let fixture = Fixture::new()?;
    let edges: [Edge; 0] = [];
    let snapshot = fixture.snapshot(&edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let snapshots = vec![snapshot; inventory_assessment::history::h01::MAX_HISTORY_SNAPSHOTS + 1];
    let unresolved: Vec<Vec<UnresolvedReference>> = std::iter::repeat_with(Vec::new)
        .take(snapshots.len())
        .collect();
    let result = fixture.compare_history(&snapshots, &unresolved);
    assert!(matches!(
        result,
        Err(inventory_assessment::history::h04::RelationshipHistoryError::TooManySnapshots)
    ));
    Ok(())
}

#[test]
fn relationship_history_rejects_input_budget_exhaustion() -> TestResult {
    let fixture = Fixture::new()?;
    let edges: [Edge; 0] = [];
    let first = fixture.snapshot(&edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let second = fixture.snapshot(&edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let snapshots = [first, second];
    let reference_count = 131_073;
    let mut unresolved = Vec::new();
    unresolved
        .try_reserve_exact(reference_count)
        .map_err(|error| format!("could not reserve bounded test evidence: {error}"))?;
    let edge = fixture.edge(0, 1)?;
    std::iter::repeat_with(|| fixture.unresolved(&edge, "AWS::EC2::NetworkInterface", "target"))
        .take(reference_count)
        .try_for_each(|candidate| {
            unresolved.push(candidate?);
            Ok::<_, Box<dyn std::error::Error>>(())
        })?;
    let revisions = [unresolved, Vec::new()];
    let result = fixture.compare_history(&snapshots, &revisions);
    assert!(matches!(
        result,
        Err(inventory_assessment::history::h04::RelationshipHistoryError::ResourceLimit)
    ));
    Ok(())
}

#[test]
fn relationship_history_caller_preserves_adverse_evidence_between_revisions() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let empty_edges: [Edge; 0] = [];
    let present_edges = [edge.clone()];
    let absent = fixture.snapshot(&empty_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let absent_again =
        fixture.snapshot(&empty_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let absent_clean =
        fixture.snapshot(&empty_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let present_again = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let repeated_present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let candidate = fixture.unresolved(&edge, "AWS::EC2::NetworkInterface", "target")?;
    let empty_refs: [UnresolvedReference; 0] = [];
    let candidate_refs = [candidate];
    let revisions = [
        absent,
        present,
        absent_again,
        absent_clean,
        present_again,
        repeated_present,
    ];
    let unresolved = [
        empty_refs.as_slice(),
        empty_refs.as_slice(),
        candidate_refs.as_slice(),
        empty_refs.as_slice(),
        empty_refs.as_slice(),
        empty_refs.as_slice(),
    ];

    let history = fixture.compare_history(&revisions, &unresolved)?;
    assert_eq!(history.len(), 5);
    let [added_pair, adverse, adverse_cleared, recovered, repeated] = history.as_slice() else {
        return Err("expected five relationship comparisons".into());
    };
    let accepted = only_change(added_pair)?;
    assert_eq!(accepted.change, Change::Added(edge.clone()));
    assert_eq!(
        only_change(adverse)?.change,
        Change::UncertainRemoval(edge.clone())
    );
    assert_eq!(adverse.head_unresolved.len(), 1);
    assert!(adverse_cleared.edges.is_empty());
    assert_eq!(adverse_cleared.base_unresolved.len(), 1);
    assert!(adverse_cleared.head_unresolved.is_empty());
    assert_eq!(only_change(recovered)?.change, accepted.change);
    assert!(recovered.head_unresolved.is_empty());
    assert!(repeated.edges.is_empty());
    assert!(repeated.base_unresolved.is_empty());
    assert!(repeated.head_unresolved.is_empty());
    Ok(())
}

#[test]
fn relationship_history_rejects_late_incompatible_pair_atomically_and_recovers() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let empty_edges: [Edge; 0] = [];
    let present_edges = [edge.clone()];
    let duplicate_edges = [edge.clone(), edge.clone()];
    let absent = fixture.snapshot(&empty_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let duplicate = fixture.snapshot(
        &duplicate_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let invalid_history = [absent.clone(), present.clone(), duplicate];
    let unresolved = [Vec::new(), Vec::new(), Vec::new()];

    assert!(matches!(
        fixture.compare_history(&invalid_history, &unresolved),
        Err(
            inventory_assessment::history::h04::RelationshipHistoryError::IncompatiblePair {
                base_index: 1,
                reason: inventory_assessment::history::h01::IdentityMismatch::DuplicateStableId,
            }
        )
    ));

    let valid_history = [absent, present.clone(), present];
    let recovered = fixture.compare_history(&valid_history, &unresolved)?;
    assert_eq!(recovered.len(), 2);
    let [accepted, unchanged] = recovered.as_slice() else {
        return Err("expected two recovered relationship comparisons".into());
    };
    assert_eq!(only_change(accepted)?.change, Change::Added(edge));
    assert!(unchanged.edges.is_empty());
    assert!(unchanged.base_unresolved.is_empty());
    assert!(unchanged.head_unresolved.is_empty());
    Ok(())
}

fn only_change(
    comparison: &inventory_assessment::history::h04::RelationshipComparison,
) -> Result<&RelationshipChange, Box<dyn std::error::Error>> {
    match comparison.edges.as_slice() {
        [change] => Ok(change),
        _ => Err("expected exactly one relationship change".into()),
    }
}

#[test]
fn comparison_rejects_duplicate_edges_without_stale_evidence_and_recovers() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let duplicate_base_edges = [edge.clone(), edge.clone()];
    let empty_edges: [Edge; 0] = [];
    let invalid_base = fixture.snapshot(
        &duplicate_base_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let valid_head =
        fixture.snapshot(&empty_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let invalid = fixture.compare(
        &invalid_base,
        &[fixture.unresolved(&edge, "AWS::EC2::NetworkInterface", "target")?],
        &valid_head,
        &[],
    );
    assert_eq!(
        invalid.comparability,
        Comparability::Incompatible(
            inventory_assessment::history::h01::IdentityMismatch::DuplicateStableId
        )
    );
    assert!(invalid.edges.is_empty());
    assert!(invalid.base_unresolved.is_empty());
    assert!(invalid.head_unresolved.is_empty());

    let invalid_head_edges = [edge.clone(), edge.clone()];
    let invalid_head = fixture.snapshot(
        &invalid_head_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let invalid_head_result = fixture.compare(&valid_head, &[], &invalid_head, &[]);
    assert_eq!(
        invalid_head_result.comparability,
        Comparability::Incompatible(
            inventory_assessment::history::h01::IdentityMismatch::DuplicateStableId
        )
    );
    assert!(invalid_head_result.edges.is_empty());
    assert!(invalid_head_result.base_unresolved.is_empty());
    assert!(invalid_head_result.head_unresolved.is_empty());

    let present_edges = [edge.clone()];
    let valid_base = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let recovered = fixture.compare(&valid_base, &[], &valid_head, &[]);
    assert_eq!(recovered.comparability, Comparability::Comparable);
    assert_eq!(only_change(&recovered)?.change, Change::Removed(edge));
    Ok(())
}

fn unsupported_scope_snapshot<'a>(
    fixture: &'a Fixture,
    edges: &'a [Edge],
) -> Result<inventory_assessment::history::h01::Snapshot<'a>, Box<dyn std::error::Error>> {
    let mut snapshot = fixture.snapshot(edges, ScopeOutcome::Complete, Completeness::Complete)?;
    snapshot
        .scopes
        .insert(fixture.selected_scope.clone(), ScopeOutcome::Unsupported);
    Ok(snapshot)
}

#[test]
fn unsupported_scope_rejects_comparison_without_stale_evidence_and_recovers() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let present_edges = [edge.clone()];
    let absent_edges: [Edge; 0] = [];
    let valid_base = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let valid_head = fixture.snapshot(
        &absent_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let unsupported = unsupported_scope_snapshot(&fixture, &absent_edges)?;
    let rejected = fixture.compare(&valid_base, &[], &unsupported, &[]);
    assert_eq!(
        rejected.comparability,
        Comparability::Incompatible(
            inventory_assessment::history::h01::IdentityMismatch::SnapshotCompleteness
        )
    );
    assert!(rejected.edges.is_empty());
    assert!(rejected.base_unresolved.is_empty());
    assert!(rejected.head_unresolved.is_empty());

    let recovered = fixture.compare(&valid_base, &[], &valid_head, &[]);
    assert_eq!(recovered.comparability, Comparability::Comparable);
    assert_eq!(only_change(&recovered)?.change, Change::Removed(edge));
    Ok(())
}

fn assert_unresolved_evidence(
    candidate: &UnresolvedReference,
    comparison: &inventory_assessment::history::h04::RelationshipComparison,
) -> TestResult {
    let evidence = comparison
        .head_unresolved
        .first()
        .ok_or("unresolved endpoint evidence was not preserved")?;
    let source_component = candidate
        .target
        .components()
        .first()
        .ok_or("candidate component fixture was empty")?;
    let evidence_component = evidence
        .target
        .components
        .first()
        .ok_or("unresolved component evidence was not preserved")?;
    assert_eq!(&evidence.from, &candidate.from);
    assert_eq!(&evidence.relation, &candidate.relation);
    assert_eq!(evidence.source, candidate.source);
    assert_eq!(&evidence.target.account, candidate.target.account());
    assert_eq!(&evidence.target.region, candidate.target.region());
    assert_eq!(&evidence.target.kind, candidate.target.kind());
    assert_eq!(&evidence.target.value, candidate.target.value());
    assert_eq!(evidence.target.mode, candidate.target.mode());
    assert_eq!(evidence.target.path.as_slice(), candidate.target.path());
    assert_eq!(
        evidence.target.candidate_kinds.as_slice(),
        candidate.target.candidate_kinds()
    );
    assert_eq!(evidence_component.mode, source_component.mode);
    assert_eq!(
        evidence_component.path.as_slice(),
        source_component.path.as_ref()
    );
    assert_eq!(&evidence_component.value, &source_component.value);
    Ok(())
}

#[test]
fn directional_reversal_is_removal_plus_addition_and_new_dependency_keeps_scope_proof() -> TestResult
{
    let fixture = Fixture::new()?;
    let forward = fixture.edge(0, 1)?;
    let reverse = fixture.edge(1, 0)?;
    let no_edges: [Edge; 0] = [];
    let base_edges = [forward.clone()];
    let reversed_edges = [reverse.clone()];
    let base = fixture.snapshot(&base_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let reversed = fixture.snapshot(
        &reversed_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;

    let comparison = fixture.compare(&base, &[], &reversed, &[]);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    assert_eq!(comparison.edges.len(), 2);
    assert!(comparison.edges.iter().any(|change| {
        change.change == Change::Removed(forward.clone())
            && change.evidence.base.edge_present
            && !change.evidence.head.edge_present
            && change.evidence.head.unresolved_candidates.is_empty()
    }));
    assert!(comparison.edges.iter().any(|change| {
        change.change == Change::Added(reverse.clone())
            && !change.evidence.base.edge_present
            && change.evidence.head.edge_present
    }));
    let candidate = fixture.unresolved(&forward, "AWS::EC2::NetworkInterface", "target")?;
    let conservative_reversal =
        fixture.compare(&base, &[], &reversed, std::slice::from_ref(&candidate));
    assert!(
        conservative_reversal
            .edges
            .iter()
            .any(|change| { change.change == Change::UncertainRemoval(forward.clone()) })
    );
    assert!(
        conservative_reversal
            .edges
            .iter()
            .any(|change| { change.change == Change::Added(reverse.clone()) })
    );

    let added = fixture.edge(0, 1)?;
    let empty = fixture.snapshot(&no_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let dependency = [added.clone()];
    let with_dependency =
        fixture.snapshot(&dependency, ScopeOutcome::Complete, Completeness::Complete)?;
    let added_result = fixture.compare(&empty, &[], &with_dependency, &[]);
    assert_eq!(added_result.comparability, Comparability::Comparable);
    let change = only_change(&added_result)?;
    assert_eq!(change.change, Change::Added(added));
    assert_eq!(
        change.evidence.base.edge_completeness,
        Completeness::Complete
    );
    assert_eq!(change.evidence.base.source_scopes.len(), 1);
    assert_eq!(
        change
            .evidence
            .base
            .source_scopes
            .first()
            .map(|scope| scope.outcome),
        Some(ScopeOutcome::Complete)
    );
    assert!(change.evidence.head.edge_present);
    Ok(())
}

#[test]
fn relation_is_part_of_directed_edge_identity() -> TestResult {
    let fixture = Fixture::new()?;
    let original = fixture.edge(0, 1)?;
    let original_edges = [original.clone()];
    let original_snapshot = fixture.snapshot(
        &original_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let changed_relation = Edge {
        relation: inventory_core::inventory::Relation::parse("depends-on")?,
        ..original.clone()
    };
    let changed_relation_edges = [changed_relation.clone()];
    let relation_snapshot = fixture.snapshot(
        &changed_relation_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let relation_diff = fixture.compare(&original_snapshot, &[], &relation_snapshot, &[]);
    assert_eq!(relation_diff.comparability, Comparability::Comparable);
    assert_eq!(relation_diff.edges.len(), 2);
    assert!(
        relation_diff
            .edges
            .iter()
            .any(|change| { change.change == Change::Removed(original.clone()) })
    );
    assert!(
        relation_diff
            .edges
            .iter()
            .any(|change| { change.change == Change::Added(changed_relation.clone()) })
    );

    Ok(())
}

#[test]
fn edge_source_is_part_of_typed_identity() -> TestResult {
    let fixture = Fixture::new()?;
    let original = fixture.edge(0, 1)?;
    let original_edges = [original.clone()];
    let original_snapshot = fixture.snapshot(
        &original_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let changed_source = Edge {
        source: EdgeSource::ReviewedRule,
        ..original.clone()
    };
    let changed_source_edges = [changed_source.clone()];
    let source_snapshot = fixture.snapshot(
        &changed_source_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let source_diff = fixture.compare(&original_snapshot, &[], &source_snapshot, &[]);
    assert_eq!(source_diff.comparability, Comparability::Comparable);
    assert_eq!(source_diff.edges.len(), 2);
    assert!(
        source_diff
            .edges
            .iter()
            .any(|change| { change.change == Change::Removed(original.clone()) })
    );
    assert!(
        source_diff
            .edges
            .iter()
            .any(|change| { change.change == Change::Added(changed_source.clone()) })
    );
    Ok(())
}

#[test]
fn unresolved_candidate_prevents_removal_and_preserves_resolution_details() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let present_edges = [edge.clone()];
    let absent_edges: [Edge; 0] = [];
    let present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let absent = fixture.snapshot(
        &absent_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let candidate = fixture.unresolved(&edge, "AWS::EC2::NetworkInterface", "target")?;
    let comparison = fixture.compare(&present, &[], &absent, std::slice::from_ref(&candidate));
    assert_eq!(comparison.comparability, Comparability::Comparable);
    let change = only_change(&comparison)?;
    assert_eq!(change.change, Change::UncertainRemoval(edge.clone()));
    let candidate_evidence = change
        .evidence
        .head
        .unresolved_candidates
        .first()
        .ok_or("matching candidate evidence was not preserved")?;
    assert_eq!(
        candidate_evidence
            .canonical_id
            .as_ref()
            .map(ResourceId::as_str),
        Some("target")
    );
    assert_eq!(candidate_evidence.kind.as_str(), edge.to.kind.as_str());
    assert!(candidate_evidence.reference_index < comparison.head_unresolved.len());
    assert_unresolved_evidence(&candidate, &comparison)?;
    Ok(())
}

#[test]
fn mismatched_candidate_does_not_block_removal_but_is_still_reported() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let present_edges = [edge.clone()];
    let absent_edges: [Edge; 0] = [];
    let present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let absent = fixture.snapshot(
        &absent_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let target_kind = inventory_core::inventory::Kind::parse("AWS::EC2::NetworkInterface")?;
    let other_candidate = inventory_core::inventory::Kind::parse("AWS::S3::Bucket")?;
    let target = ReferenceTarget::typed(ReferenceTargetInput {
        account: edge.to.account.clone(),
        region: edge.to.region.clone(),
        kind: target_kind.clone(),
        path: Vec::new(),
        value: ResourceId::parse("target")?,
        mode: RelationTargetMode::CanonicalId,
    })?
    .with_candidate_kinds(vec![target_kind, other_candidate])?;
    let candidate = UnresolvedReference {
        from: edge.from.clone(),
        relation: edge.relation.clone(),
        source: edge.source,
        target,
    };

    let comparison = fixture.compare(&present, &[], &absent, &[candidate]);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    let change = only_change(&comparison)?;
    assert_eq!(change.change, Change::Removed(edge));
    assert!(change.evidence.head.unresolved_candidates.is_empty());
    assert_eq!(comparison.head_unresolved.len(), 1);
    assert_eq!(
        comparison
            .head_unresolved
            .first()
            .map(|item| item.target.kind.as_str()),
        Some("AWS::EC2::NetworkInterface")
    );
    Ok(())
}

#[test]
fn out_of_scope_unresolved_source_rejects_comparison_without_stale_results() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let present_edges = [edge.clone()];
    let absent_edges: [Edge; 0] = [];
    let present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let absent = fixture.snapshot(
        &absent_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let mut candidate = fixture.unresolved(&edge, "AWS::EC2::NetworkInterface", "different-id")?;
    candidate.from.account = inventory_core::inventory::AccountId::parse("210987654321")?;

    let rejected = fixture.compare(&present, &[], &absent, &[candidate]);
    assert_eq!(
        rejected.comparability,
        Comparability::Incompatible(inventory_assessment::history::h01::IdentityMismatch::Record)
    );
    assert!(rejected.edges.is_empty());
    assert!(rejected.head_unresolved.is_empty());

    let recovered = fixture.compare(&present, &[], &absent, &[]);
    assert_eq!(recovered.comparability, Comparability::Comparable);
    assert_eq!(only_change(&recovered)?.change, Change::Removed(edge));
    Ok(())
}

#[test]
fn partial_scope_and_edge_evidence_never_confirm_removal() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let present_edges = [edge.clone()];
    let absent_edges: [Edge; 0] = [];
    let present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let partial = fixture.snapshot(&absent_edges, ScopeOutcome::Partial, Completeness::Partial)?;
    let comparison = fixture.compare(&present, &[], &partial, &[]);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    let change = only_change(&comparison)?;
    assert_eq!(change.change, Change::UncertainRemoval(edge.clone()));
    assert_eq!(
        change.evidence.head.edge_completeness,
        Completeness::Partial
    );
    assert!(
        change
            .evidence
            .head
            .source_scopes
            .iter()
            .any(|scope| { scope.outcome == ScopeOutcome::Partial })
    );

    let partial_scope =
        fixture.snapshot(&absent_edges, ScopeOutcome::Partial, Completeness::Complete)?;
    let scope_comparison = fixture.compare(&present, &[], &partial_scope, &[]);
    let resolved_change = only_change(&scope_comparison)?;
    assert_eq!(resolved_change.change, Change::UncertainRemoval(edge));
    assert_eq!(
        resolved_change.evidence.head.edge_completeness,
        Completeness::Complete
    );
    assert!(
        resolved_change
            .evidence
            .head
            .source_scopes
            .iter()
            .any(|scope| { scope.outcome == ScopeOutcome::Partial })
    );
    Ok(())
}

#[test]
fn exact_prior_addition_is_restored_after_adverse_and_partial_evidence() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let present_edges = [edge.clone()];
    let absent_edges: [Edge; 0] = [];
    let present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let absent = fixture.snapshot(
        &absent_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let accepted = fixture.compare(&absent, &[], &present, &[]);
    assert_eq!(only_change(&accepted)?.change, Change::Added(edge.clone()));

    let candidate = fixture.unresolved(&edge, "AWS::EC2::NetworkInterface", "target")?;
    let adverse = fixture.compare(&present, &[], &absent, &[candidate]);
    assert_eq!(
        only_change(&adverse)?.change,
        Change::UncertainRemoval(edge.clone())
    );
    let partial = fixture.snapshot(&absent_edges, ScopeOutcome::Partial, Completeness::Partial)?;
    assert_eq!(
        only_change(&fixture.compare(&present, &[], &partial, &[]))?.change,
        Change::UncertainRemoval(edge.clone())
    );

    let restored = fixture.compare(&absent, &[], &present, &[]);
    assert_eq!(restored, accepted);
    assert_eq!(only_change(&restored)?.change, Change::Added(edge));
    Ok(())
}

#[test]
fn removal_requires_every_selected_source_scope_and_records_each_scope_result() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let present_edges = [edge.clone()];
    let absent_edges: [Edge; 0] = [];
    let second_scope = fixture.additional_emitting_scope()?;
    let selected_scopes = BTreeSet::from([fixture.selected_scope.clone(), second_scope.clone()]);
    let present = fixture.snapshot_with_scopes(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
        selected_scopes.clone(),
    )?;
    let complete = fixture.snapshot_with_scopes(
        &absent_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
        selected_scopes.clone(),
    )?;
    let mut partial = fixture.snapshot_with_scopes(
        &absent_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
        selected_scopes,
    )?;
    partial
        .scopes
        .insert(second_scope.clone(), ScopeOutcome::Partial);

    let confirmed = fixture.compare(&present, &[], &complete, &[]);
    let change = only_change(&confirmed)?;
    assert_eq!(change.change, Change::Removed(edge.clone()));
    assert_eq!(change.evidence.head.source_scopes.len(), 2);
    assert!(
        change
            .evidence
            .head
            .source_scopes
            .iter()
            .all(|scope| { scope.outcome == ScopeOutcome::Complete })
    );

    let uncertain = fixture.compare(&present, &[], &partial, &[]);
    let resolved_change = only_change(&uncertain)?;
    assert_eq!(resolved_change.change, Change::UncertainRemoval(edge));
    assert_eq!(resolved_change.evidence.head.source_scopes.len(), 2);
    assert!(
        resolved_change
            .evidence
            .head
            .source_scopes
            .iter()
            .any(|scope| { scope.scope == second_scope && scope.outcome == ScopeOutcome::Partial })
    );
    Ok(())
}

#[test]
fn every_matching_candidate_retains_its_reference_index_and_resolution_evidence() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge(0, 1)?;
    let present_edges = [edge.clone()];
    let absent_edges: [Edge; 0] = [];
    let present = fixture.snapshot(
        &present_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let absent = fixture.snapshot(
        &absent_edges,
        ScopeOutcome::Complete,
        Completeness::Complete,
    )?;
    let canonical = fixture.unresolved(&edge, "AWS::EC2::NetworkInterface", "target")?;
    let selected_fields = fixture.unresolved_by_selected_fields(&edge)?;
    let unresolved = [canonical, selected_fields];

    let comparison = fixture.compare(&present, &[], &absent, &unresolved);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    let change = only_change(&comparison)?;
    assert_eq!(change.change, Change::UncertainRemoval(edge.clone()));
    let matches = &change.evidence.head.unresolved_candidates;
    assert_eq!(matches.len(), 2);
    let first_match = matches
        .first()
        .ok_or("first unresolved match was missing")?;
    let second_match = matches
        .get(1)
        .ok_or("second unresolved match was missing")?;
    assert_eq!(first_match.reference_index, 0);
    assert_eq!(second_match.reference_index, 1);
    assert_eq!(
        first_match.canonical_id.as_ref().map(ResourceId::as_str),
        Some("target")
    );
    assert_eq!(second_match.canonical_id, None);
    assert_eq!(comparison.head_unresolved.len(), 2);
    let first_reference = comparison
        .head_unresolved
        .first()
        .ok_or("first reference was missing")?;
    let second_reference = comparison
        .head_unresolved
        .get(1)
        .ok_or("second reference was missing")?;
    assert_eq!(first_reference.target.mode, RelationTargetMode::CanonicalId);
    assert_eq!(
        second_reference.target.mode,
        RelationTargetMode::SelectedFields
    );
    assert_eq!(
        second_reference.target.path,
        unresolved
            .get(1)
            .ok_or("second unresolved input was missing")?
            .target
            .path()
    );
    Ok(())
}

#[test]
fn unresolved_candidate_in_base_does_not_become_a_new_dependency() -> TestResult {
    let fixture = Fixture::new()?;
    let edge = fixture.edge_to_unselected_target_kind()?;
    let empty_edges: [Edge; 0] = [];
    let added_edges = [edge.clone()];
    let base = fixture.snapshot(&empty_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let head = fixture.snapshot(&added_edges, ScopeOutcome::Complete, Completeness::Complete)?;
    let candidate = fixture.unresolved(&edge, "AWS::EC2::NetworkInterface", "target")?;
    assert_unselected_target_evidence(&edge, &candidate);
    let comparison = fixture.compare(&base, std::slice::from_ref(&candidate), &head, &[]);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    assert!(comparison.edges.is_empty());
    assert_base_candidate_preserved(&comparison, &edge, &candidate)?;
    Ok(())
}

fn assert_unselected_target_evidence(edge: &Edge, candidate: &UnresolvedReference) {
    assert_eq!(candidate.target.account(), &edge.to.account);
    assert_eq!(candidate.target.region(), &edge.to.region);
}

fn assert_base_candidate_preserved(
    comparison: &inventory_assessment::history::h04::RelationshipComparison,
    edge: &Edge,
    candidate: &UnresolvedReference,
) -> TestResult {
    let base_candidate = comparison
        .base_unresolved
        .first()
        .ok_or("unresolved candidate was not reported")?;
    if base_candidate.target.kind != edge.to.kind {
        return Err("preserved target kind did not match the unresolved target".into());
    }
    assert!(
        base_candidate
            .target
            .candidate_kinds
            .iter()
            .any(|kind| kind.as_str() == "AWS::S3::Bucket")
    );
    assert_eq!(
        base_candidate.target.candidate_kinds,
        candidate.target.candidate_kinds()
    );
    Ok(())
}
