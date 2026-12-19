pub use super::h01::{Change, Comparability, IdentityMismatch};
use super::h01::{Completeness, MAX_HISTORY_EDGES, Snapshot, validate_snapshot_comparability};
use inventory_core::{
    catalog::runtime::{RelationTargetMode, RuntimeCatalog},
    inventory::{
        AccountId, Edge, EdgeSource, Kind, Region, Relation, ResourceId, ResourceKey, ScopeKey,
        ScopeOutcome, UnresolvedReference,
    },
    record::FieldId,
};
use std::{collections::BTreeMap, ops::Range};

#[path = "h04/decision.rs"]
mod decision;
#[path = "h04/revision.rs"]
pub mod revision;
pub use revision::{
    ComparableRevisionPair, RelationshipRevision, RelationshipRevisionError, compare_revision_pair,
    publish_revision_pair,
};
#[cfg(inventory_verus)]
#[path = "h04/verus_proofs.rs"]
mod verus_proofs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationshipComparison {
    pub comparability: Comparability,
    pub edges: Vec<RelationshipChange>,
    pub base_unresolved: Vec<UnresolvedEndpointEvidence>,
    pub head_unresolved: Vec<UnresolvedEndpointEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationshipChange {
    pub change: Change<Edge>,
    pub evidence: RelationshipEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationshipEvidence {
    pub base: EdgeRevisionEvidence,
    pub head: EdgeRevisionEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgeRevisionEvidence {
    pub edge_present: bool,
    pub edge_completeness: Completeness,
    pub source_scopes: Vec<ScopeEvidence>,
    pub unresolved_candidates: Vec<UnresolvedMatchEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeEvidence {
    pub scope: ScopeKey,
    pub outcome: ScopeOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedMatchEvidence {
    pub from: ResourceKey,
    pub relation: Relation,
    pub source: EdgeSource,
    pub account: AccountId,
    pub region: Region,
    pub kind: Kind,
    pub canonical_id: Option<ResourceId>,
    pub reference_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedEndpointEvidence {
    pub from: ResourceKey,
    pub relation: Relation,
    pub source: EdgeSource,
    pub target: UnresolvedTargetEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedTargetEvidence {
    pub account: AccountId,
    pub region: Region,
    pub kind: Kind,
    pub candidate_kinds: Vec<Kind>,
    pub mode: RelationTargetMode,
    pub path: Vec<FieldId>,
    pub value: ResourceId,
    pub components: Vec<UnresolvedComponentEvidence>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedComponentEvidence {
    pub mode: RelationTargetMode,
    pub path: Vec<FieldId>,
    pub value: ResourceId,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RelationshipHistoryError {
    #[error("relationship history has too many snapshots")]
    TooManySnapshots,
    #[error("relationship history evidence count does not match snapshots")]
    EvidenceCountMismatch,
    #[error("relationship history exceeded its resource limit")]
    ResourceLimit,
    #[error("relationship snapshot pair at index {base_index} is incompatible: {reason:?}")]
    IncompatiblePair {
        base_index: usize,
        reason: IdentityMismatch,
    },
}

const MAX_RELATIONSHIP_MATCH_KEYS: usize = 262_144;
const MAX_RELATIONSHIP_OUTPUT_UNITS: usize = 262_144;

type UnresolvedIndex<'a> = Vec<(UnresolvedEndpoint<'a>, usize)>;

pub fn compare_relationship_history<U: AsRef<[UnresolvedReference]>>(
    snapshots: &[Snapshot<'_>],
    unresolved: &[U],
    catalog: &RuntimeCatalog<'_>,
) -> Result<Vec<RelationshipComparison>, RelationshipHistoryError> {
    if snapshots.len() > super::h01::MAX_HISTORY_SNAPSHOTS {
        return Err(RelationshipHistoryError::TooManySnapshots);
    }
    if snapshots.len() != unresolved.len() {
        return Err(RelationshipHistoryError::EvidenceCountMismatch);
    }
    if snapshots.len() < 2 {
        return Ok(Vec::new());
    }
    if relationship_history_input_units(snapshots, unresolved)
        .filter(|units| *units <= MAX_RELATIONSHIP_MATCH_KEYS)
        .is_none()
    {
        return Err(RelationshipHistoryError::ResourceLimit);
    }
    let capacity = snapshots
        .len()
        .checked_sub(1)
        .ok_or(RelationshipHistoryError::ResourceLimit)?;
    let mut comparisons = Vec::new();
    comparisons
        .try_reserve_exact(capacity)
        .map_err(|_| RelationshipHistoryError::ResourceLimit)?;
    let mut output_units = 0usize;
    let adjacent_snapshots = snapshots.iter().zip(snapshots.iter().skip(1));
    let adjacent_evidence = unresolved.iter().zip(unresolved.iter().skip(1));
    for (base_index, ((base, head), (base_unresolved, head_unresolved))) in
        adjacent_snapshots.zip(adjacent_evidence).enumerate()
    {
        let comparison = compare_relationship_revisions(
            base,
            base_unresolved.as_ref(),
            head,
            head_unresolved.as_ref(),
            catalog,
            catalog,
        );
        if let Comparability::Incompatible(reason) = &comparison.comparability {
            return Err(RelationshipHistoryError::IncompatiblePair {
                base_index,
                reason: reason.clone(),
            });
        }
        output_units = relationship_history_output_units(output_units, &comparison)
            .ok_or(RelationshipHistoryError::ResourceLimit)?;
        comparisons.push(comparison);
    }
    Ok(comparisons)
}

fn relationship_history_input_units<U: AsRef<[UnresolvedReference]>>(
    snapshots: &[Snapshot<'_>],
    unresolved: &[U],
) -> Option<usize> {
    snapshots
        .iter()
        .try_fold(0usize, |total, snapshot| {
            total.checked_add(snapshot.edges.len())
        })
        .and_then(|total| {
            unresolved.iter().try_fold(total, |count, references| {
                count.checked_add(unresolved_evidence_units(references.as_ref())?)
            })
        })
}

fn relationship_history_output_units(
    current: usize,
    comparison: &RelationshipComparison,
) -> Option<usize> {
    current
        .checked_add(comparison.edges.len())
        .and_then(|units| units.checked_add(comparison.base_unresolved.len()))
        .and_then(|units| units.checked_add(comparison.head_unresolved.len()))
        .filter(|units| *units <= MAX_RELATIONSHIP_OUTPUT_UNITS)
}

pub fn compare_relationship_revisions(
    base: &Snapshot<'_>,
    base_unresolved: &[UnresolvedReference],
    head: &Snapshot<'_>,
    head_unresolved: &[UnresolvedReference],
    base_catalog: &RuntimeCatalog<'_>,
    head_catalog: &RuntimeCatalog<'_>,
) -> RelationshipComparison {
    let prepared = match prepare_comparison(
        base,
        base_unresolved,
        head,
        head_unresolved,
        base_catalog,
        head_catalog,
    ) {
        Ok(prepared) => prepared,
        Err(reason) => return incompatible(reason),
    };
    let mut changes = Vec::new();
    let mut evidence_units = prepared.endpoint_evidence_units;
    let context = ComparisonContext {
        base,
        head,
        base_catalog,
        head_catalog,
    };
    if let Err(reason) = compare_removals(
        &context,
        &prepared.base_edges,
        &prepared.head_edges,
        &prepared.head_unresolved,
        &mut changes,
        &mut evidence_units,
    ) {
        return incompatible(reason);
    }
    if let Err(reason) = compare_additions(
        &context,
        &prepared.base_edges,
        &prepared.head_edges,
        &prepared.base_unresolved,
        &mut changes,
        &mut evidence_units,
    ) {
        return incompatible(reason);
    }
    RelationshipComparison {
        comparability: Comparability::Comparable,
        edges: changes,
        base_unresolved: prepared.base_unresolved_evidence,
        head_unresolved: prepared.head_unresolved_evidence,
    }
}

struct PreparedComparison<'base_edges, 'head_edges, 'base_unresolved, 'head_unresolved> {
    base_edges: EdgeIndex<'base_edges>,
    head_edges: EdgeIndex<'head_edges>,
    base_unresolved: UnresolvedIndex<'base_unresolved>,
    head_unresolved: UnresolvedIndex<'head_unresolved>,
    base_unresolved_evidence: Vec<UnresolvedEndpointEvidence>,
    head_unresolved_evidence: Vec<UnresolvedEndpointEvidence>,
    endpoint_evidence_units: usize,
}

fn prepare_comparison<'base_edges, 'base_unresolved, 'head_edges, 'head_unresolved>(
    base: &Snapshot<'base_edges>,
    base_unresolved: &'base_unresolved [UnresolvedReference],
    head: &Snapshot<'head_edges>,
    head_unresolved: &'head_unresolved [UnresolvedReference],
    base_catalog: &RuntimeCatalog<'_>,
    head_catalog: &RuntimeCatalog<'_>,
) -> Result<
    PreparedComparison<'base_edges, 'head_edges, 'base_unresolved, 'head_unresolved>,
    IdentityMismatch,
> {
    validate_snapshot_comparability(base, head, base_catalog, head_catalog)?;
    if base_unresolved.len() > MAX_HISTORY_EDGES || head_unresolved.len() > MAX_HISTORY_EDGES {
        return Err(IdentityMismatch::Limit);
    }
    let base_edges = unique_edges(base.edges)?;
    let head_edges = unique_edges(head.edges)?;
    let endpoint_evidence_units = unresolved_evidence_units(base_unresolved)
        .and_then(|base_units| {
            unresolved_evidence_units(head_unresolved)
                .and_then(|head_units| base_units.checked_add(head_units))
        })
        .filter(|units| *units <= MAX_RELATIONSHIP_MATCH_KEYS)
        .ok_or(IdentityMismatch::Limit)?;
    validate_unresolved_sources(base_unresolved, base, base_catalog)?;
    validate_unresolved_sources(head_unresolved, head, head_catalog)?;
    let base_unresolved_index = index_unresolved(base_unresolved)?;
    let head_unresolved_index = index_unresolved(head_unresolved)?;
    Ok(PreparedComparison {
        base_edges,
        head_edges,
        base_unresolved: base_unresolved_index,
        head_unresolved: head_unresolved_index,
        base_unresolved_evidence: unresolved_evidence(base_unresolved)?,
        head_unresolved_evidence: unresolved_evidence(head_unresolved)?,
        endpoint_evidence_units,
    })
}

fn validate_unresolved_sources(
    references: &[UnresolvedReference],
    snapshot: &Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
) -> Result<(), IdentityMismatch> {
    for reference in references {
        if !unresolved_source_is_scoped(reference, snapshot, catalog) {
            return Err(IdentityMismatch::Record);
        }
    }
    Ok(())
}

fn unresolved_source_is_scoped(
    reference: &UnresolvedReference,
    snapshot: &Snapshot<'_>,
    catalog: &RuntimeCatalog<'_>,
) -> bool {
    snapshot.selected_scopes.iter().any(|scope| {
        scope.account() == &reference.from.account
            && scope.region() == &reference.from.region
            && super::h01::scope_emits_kind(scope, catalog, &reference.from.kind)
    })
}

fn unresolved_evidence_units(references: &[UnresolvedReference]) -> Option<usize> {
    references.iter().try_fold(0usize, |total, reference| {
        let component_units =
            reference
                .target
                .components()
                .iter()
                .try_fold(0usize, |count, component| {
                    count
                        .checked_add(1)
                        .and_then(|value| value.checked_add(component.path.len()))
                });
        total
            .checked_add(1)
            .and_then(|value| value.checked_add(reference.target.candidate_kinds().len()))
            .and_then(|value| value.checked_add(reference.target.path().len()))
            .and_then(|value| value.checked_add(component_units?))
            .filter(|value| *value <= MAX_RELATIONSHIP_MATCH_KEYS)
    })
}

fn unresolved_evidence(
    references: &[UnresolvedReference],
) -> Result<Vec<UnresolvedEndpointEvidence>, IdentityMismatch> {
    if unresolved_evidence_units(references).is_none() {
        return Err(IdentityMismatch::Limit);
    }
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(references.len())
        .map_err(|_| IdentityMismatch::Limit)?;
    for reference in references {
        evidence.push(unresolved_reference_evidence(reference)?);
    }
    Ok(evidence)
}

fn unresolved_reference_evidence(
    reference: &UnresolvedReference,
) -> Result<UnresolvedEndpointEvidence, IdentityMismatch> {
    let target = &reference.target;
    let mut candidate_kinds = Vec::new();
    candidate_kinds
        .try_reserve_exact(target.candidate_kinds().len())
        .map_err(|_| IdentityMismatch::Limit)?;
    candidate_kinds.extend_from_slice(target.candidate_kinds());
    let mut path = Vec::new();
    path.try_reserve_exact(target.path().len())
        .map_err(|_| IdentityMismatch::Limit)?;
    path.extend_from_slice(target.path());
    let mut components = Vec::new();
    components
        .try_reserve_exact(target.components().len())
        .map_err(|_| IdentityMismatch::Limit)?;
    for component in target.components() {
        let mut component_path = Vec::new();
        component_path
            .try_reserve_exact(component.path.len())
            .map_err(|_| IdentityMismatch::Limit)?;
        component_path.extend_from_slice(&component.path);
        components.push(UnresolvedComponentEvidence {
            mode: component.mode,
            path: component_path,
            value: component.value.clone(),
        });
    }
    Ok(UnresolvedEndpointEvidence {
        from: reference.from.clone(),
        relation: reference.relation.clone(),
        source: reference.source,
        target: UnresolvedTargetEvidence {
            account: target.account().clone(),
            region: target.region().clone(),
            kind: target.kind().clone(),
            candidate_kinds,
            mode: target.mode(),
            path,
            value: target.value().clone(),
            components,
        },
    })
}

type EdgeIdentity<'a> = (&'a ResourceKey, &'a ResourceKey, &'a Relation, u8);
type EdgeIndex<'a> = BTreeMap<EdgeIdentity<'a>, &'a Edge>;

fn edge_identity(edge: &Edge) -> EdgeIdentity<'_> {
    (
        &edge.from,
        &edge.to,
        &edge.relation,
        edge_source_code(edge.source),
    )
}

fn unique_edges(edges: &[Edge]) -> Result<EdgeIndex<'_>, IdentityMismatch> {
    if edges.len() > MAX_HISTORY_EDGES {
        return Err(IdentityMismatch::Limit);
    }
    let mut index = BTreeMap::new();
    for edge in edges {
        if index.insert(edge_identity(edge), edge).is_some() {
            return Err(IdentityMismatch::DuplicateStableId);
        }
    }
    Ok(index)
}

fn edge_source_code(source: EdgeSource) -> u8 {
    match source {
        EdgeSource::Model => 0,
        EdgeSource::ReviewedRule => 1,
        EdgeSource::InferredExact => 2,
    }
}

type UnresolvedEndpoint<'a> = (
    &'a ResourceKey,
    &'a Relation,
    u8,
    &'a AccountId,
    &'a Region,
    &'a Kind,
    Option<&'a ResourceId>,
);

fn index_unresolved<'a>(
    references: &'a [UnresolvedReference],
) -> Result<UnresolvedIndex<'a>, IdentityMismatch> {
    let key_count = unresolved_key_count(references)?;
    let mut index = Vec::new();
    index
        .try_reserve_exact(key_count)
        .map_err(|_| IdentityMismatch::Limit)?;
    for (reference_index, reference) in references.iter().enumerate() {
        let canonical_id = reference_canonical_id(reference)?;
        for kind in reference.target.candidate_kinds() {
            index.push((
                (
                    &reference.from,
                    &reference.relation,
                    edge_source_code(reference.source),
                    reference.target.account(),
                    reference.target.region(),
                    kind,
                    canonical_id,
                ),
                reference_index,
            ));
        }
    }
    index.sort_unstable_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    Ok(index)
}

fn unresolved_key_count(references: &[UnresolvedReference]) -> Result<usize, IdentityMismatch> {
    references.iter().try_fold(0usize, |count, reference| {
        count
            .checked_add(reference.target.candidate_kinds().len())
            .filter(|total| *total <= MAX_RELATIONSHIP_MATCH_KEYS)
            .ok_or(IdentityMismatch::Limit)
    })
}

fn reference_canonical_id(
    reference: &UnresolvedReference,
) -> Result<Option<&ResourceId>, IdentityMismatch> {
    let mut canonical_id = (reference.target.mode() == RelationTargetMode::CanonicalId)
        .then_some(reference.target.value());
    let mut canonical_conflict = false;
    for component in reference.target.components() {
        if component.mode != RelationTargetMode::CanonicalId {
            continue;
        }
        if let Some(existing) = canonical_id {
            canonical_conflict = decision::canonical_identity_conflict(
                canonical_conflict,
                existing == &component.value,
            );
        } else {
            canonical_id = Some(&component.value);
        }
    }
    if !decision::unresolved_reference_identity_admitted(!canonical_conflict) {
        return Err(IdentityMismatch::Record);
    }
    Ok(canonical_id)
}

fn unresolved_keys(edge: &Edge) -> [UnresolvedEndpoint<'_>; 2] {
    let prefix = (
        &edge.from,
        &edge.relation,
        edge_source_code(edge.source),
        &edge.to.account,
        &edge.to.region,
        &edge.to.kind,
    );
    [
        (
            prefix.0, prefix.1, prefix.2, prefix.3, prefix.4, prefix.5, None,
        ),
        (
            prefix.0,
            prefix.1,
            prefix.2,
            prefix.3,
            prefix.4,
            prefix.5,
            Some(&edge.to.id),
        ),
    ]
}

fn matching_unresolved_count(
    index: &UnresolvedIndex<'_>,
    edge: &Edge,
) -> Result<usize, IdentityMismatch> {
    let [wildcard_key, canonical_key] = unresolved_keys(edge);
    let wildcard = unresolved_key_range(index, &wildcard_key);
    let canonical = unresolved_key_range(index, &canonical_key);
    if !decision::unresolved_reference_matches(!wildcard.is_empty(), !canonical.is_empty()) {
        return Ok(0);
    }
    wildcard
        .len()
        .checked_add(canonical.len())
        .filter(|count| *count <= MAX_RELATIONSHIP_MATCH_KEYS)
        .ok_or(IdentityMismatch::Limit)
}

fn unresolved_key_range(index: &UnresolvedIndex<'_>, key: &UnresolvedEndpoint<'_>) -> Range<usize> {
    let start = index.partition_point(|entry| entry.0 < *key);
    let end = index.partition_point(|entry| entry.0 <= *key);
    start..end
}

fn matching_unresolved(
    index: &UnresolvedIndex<'_>,
    edge: &Edge,
) -> Result<Vec<UnresolvedMatchEvidence>, IdentityMismatch> {
    let count = matching_unresolved_count(index, edge)?;
    if count == 0 {
        return Ok(Vec::new());
    }
    let [wildcard_key, canonical_key] = unresolved_keys(edge);
    let wildcard = unresolved_key_range(index, &wildcard_key);
    let canonical = unresolved_key_range(index, &canonical_key);
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(count)
        .map_err(|_| IdentityMismatch::Limit)?;
    append_unresolved_matches(index, wildcard, &mut evidence)?;
    append_unresolved_matches(index, canonical, &mut evidence)?;
    evidence.sort_unstable_by_key(|candidate| candidate.reference_index);
    Ok(evidence)
}

fn append_unresolved_matches(
    index: &UnresolvedIndex<'_>,
    range: Range<usize>,
    evidence: &mut Vec<UnresolvedMatchEvidence>,
) -> Result<(), IdentityMismatch> {
    for (key, reference_index) in index.get(range).ok_or(IdentityMismatch::Limit)? {
        evidence.push(UnresolvedMatchEvidence {
            from: key.0.clone(),
            relation: key.1.clone(),
            source: edge_source_from_code(key.2),
            account: key.3.clone(),
            region: key.4.clone(),
            kind: key.5.clone(),
            canonical_id: key.6.cloned(),
            reference_index: *reference_index,
        });
    }
    Ok(())
}

fn edge_source_from_code(code: u8) -> EdgeSource {
    match code {
        0 => EdgeSource::Model,
        1 => EdgeSource::ReviewedRule,
        _ => EdgeSource::InferredExact,
    }
}

fn source_scope_evidence(
    snapshot: &Snapshot<'_>,
    source: &ResourceKey,
    catalog: &RuntimeCatalog<'_>,
) -> Result<Vec<ScopeEvidence>, IdentityMismatch> {
    let applicable_count = snapshot
        .selected_scopes
        .iter()
        .filter(|scope| source_scope_emits(scope, source, catalog))
        .count();
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(applicable_count)
        .map_err(|_| IdentityMismatch::Limit)?;
    for scope in &snapshot.selected_scopes {
        if source_scope_emits(scope, source, catalog) {
            let Some(outcome) = snapshot.scopes.get(scope) else {
                return Err(IdentityMismatch::ScopeSelection);
            };
            evidence.push(ScopeEvidence {
                scope: scope.clone(),
                outcome: *outcome,
            });
        }
    }
    Ok(evidence)
}

fn source_scope_complete(
    snapshot: &Snapshot<'_>,
    source: &ResourceKey,
    catalog: &RuntimeCatalog<'_>,
) -> bool {
    let mut applicable = false;
    let mut all_scopes_complete = true;
    for scope in &snapshot.selected_scopes {
        if !source_scope_emits(scope, source, catalog) {
            continue;
        }
        applicable = true;
        all_scopes_complete &= snapshot.scopes.get(scope) == Some(&ScopeOutcome::Complete);
    }
    decision::source_scope_complete(
        snapshot.edge_completeness == Completeness::Complete,
        applicable,
        all_scopes_complete,
    )
}

fn source_scope_emits(
    scope: &ScopeKey,
    source: &ResourceKey,
    catalog: &RuntimeCatalog<'_>,
) -> bool {
    scope.account() == &source.account
        && scope.region() == &source.region
        && super::h01::scope_emits_kind(scope, catalog, &source.kind)
}

struct ComparisonContext<
    'snapshot,
    'base_snapshot,
    'head_snapshot,
    'catalog,
    'base_catalog,
    'head_catalog,
> {
    base: &'snapshot Snapshot<'base_snapshot>,
    head: &'snapshot Snapshot<'head_snapshot>,
    base_catalog: &'catalog RuntimeCatalog<'base_catalog>,
    head_catalog: &'catalog RuntimeCatalog<'head_catalog>,
}

fn revision_evidence(
    snapshot: &Snapshot<'_>,
    edge_present: bool,
    source_scopes: Vec<ScopeEvidence>,
    unresolved_candidates: Vec<UnresolvedMatchEvidence>,
) -> EdgeRevisionEvidence {
    EdgeRevisionEvidence {
        edge_present,
        edge_completeness: snapshot.edge_completeness,
        source_scopes,
        unresolved_candidates,
    }
}

fn compare_removals(
    context: &ComparisonContext<'_, '_, '_, '_, '_, '_>,
    base_edges: &EdgeIndex<'_>,
    head_edges: &EdgeIndex<'_>,
    head_unresolved: &UnresolvedIndex<'_>,
    changes: &mut Vec<RelationshipChange>,
    evidence_units: &mut usize,
) -> Result<(), IdentityMismatch> {
    for (identity, edge) in base_edges {
        if head_edges.contains_key(identity) {
            continue;
        }
        let Some(change) = removal_change(context, edge, head_unresolved, *evidence_units)? else {
            continue;
        };
        push_change(changes, evidence_units, change)?;
    }
    Ok(())
}

fn removal_change(
    context: &ComparisonContext<'_, '_, '_, '_, '_, '_>,
    edge: &Edge,
    head_unresolved: &UnresolvedIndex<'_>,
    evidence_units: usize,
) -> Result<Option<RelationshipChange>, IdentityMismatch> {
    let base_complete = source_scope_complete(context.base, &edge.from, context.base_catalog);
    let head_complete = source_scope_complete(context.head, &edge.from, context.head_catalog);
    let unresolved_count = matching_unresolved_count(head_unresolved, edge)?;
    let action = decision::edge_revision_action(
        true,
        false,
        base_complete,
        head_complete,
        false,
        unresolved_count > 0,
    );
    if !decision::action_is_known(action) {
        return Err(IdentityMismatch::Record);
    }
    if action != decision::REMOVED && action != decision::UNCERTAIN_REMOVAL {
        return Ok(None);
    }
    let base_scopes = source_scope_evidence(context.base, &edge.from, context.base_catalog)?;
    let head_scopes = source_scope_evidence(context.head, &edge.from, context.head_catalog)?;
    let unresolved_candidates = matching_unresolved(head_unresolved, edge)?;
    let change = removal_result(action, edge, unresolved_candidates.is_empty())?;
    ensure_change_budget(
        evidence_units,
        base_scopes.len(),
        head_scopes.len(),
        0,
        unresolved_count,
    )?;
    Ok(Some(RelationshipChange {
        change,
        evidence: RelationshipEvidence {
            base: revision_evidence(context.base, true, base_scopes, Vec::new()),
            head: revision_evidence(context.head, false, head_scopes, unresolved_candidates),
        },
    }))
}

fn removal_result(
    action: u8,
    edge: &Edge,
    has_no_candidates: bool,
) -> Result<Change<Edge>, IdentityMismatch> {
    match action {
        decision::REMOVED if has_no_candidates => Ok(Change::Removed(edge.clone())),
        decision::REMOVED | decision::UNCERTAIN_REMOVAL => {
            Ok(Change::UncertainRemoval(edge.clone()))
        }
        _ => Err(IdentityMismatch::Record),
    }
}

fn compare_additions(
    context: &ComparisonContext<'_, '_, '_, '_, '_, '_>,
    base_edges: &EdgeIndex<'_>,
    head_edges: &EdgeIndex<'_>,
    base_unresolved: &UnresolvedIndex<'_>,
    changes: &mut Vec<RelationshipChange>,
    evidence_units: &mut usize,
) -> Result<(), IdentityMismatch> {
    for (identity, edge) in head_edges {
        if base_edges.contains_key(identity) {
            continue;
        }
        let base_complete = source_scope_complete(context.base, &edge.from, context.base_catalog);
        let head_complete = source_scope_complete(context.head, &edge.from, context.head_catalog);
        let unresolved_count = matching_unresolved_count(base_unresolved, edge)?;
        let action = decision::edge_revision_action(
            false,
            true,
            base_complete,
            head_complete,
            unresolved_count > 0,
            false,
        );
        if !decision::action_is_known(action) {
            return Err(IdentityMismatch::Record);
        }
        if action == decision::ADDED {
            let base_scopes =
                source_scope_evidence(context.base, &edge.from, context.base_catalog)?;
            let head_scopes =
                source_scope_evidence(context.head, &edge.from, context.head_catalog)?;
            ensure_change_budget(
                *evidence_units,
                base_scopes.len(),
                head_scopes.len(),
                unresolved_count,
                0,
            )?;
            let unresolved_candidates = matching_unresolved(base_unresolved, edge)?;
            push_change(
                changes,
                evidence_units,
                RelationshipChange {
                    change: Change::Added(Edge::clone(edge)),
                    evidence: RelationshipEvidence {
                        base: revision_evidence(
                            context.base,
                            false,
                            base_scopes,
                            unresolved_candidates,
                        ),
                        head: revision_evidence(context.head, true, head_scopes, Vec::new()),
                    },
                },
            )?;
        }
    }
    Ok(())
}

fn push_change(
    changes: &mut Vec<RelationshipChange>,
    evidence_units: &mut usize,
    change: RelationshipChange,
) -> Result<(), IdentityMismatch> {
    let next_units = ensure_change_budget(
        *evidence_units,
        change.evidence.base.source_scopes.len(),
        change.evidence.head.source_scopes.len(),
        change.evidence.base.unresolved_candidates.len(),
        change.evidence.head.unresolved_candidates.len(),
    )?;
    changes
        .try_reserve(1)
        .map_err(|_| IdentityMismatch::Limit)?;
    changes.push(change);
    *evidence_units = next_units;
    Ok(())
}

fn ensure_change_budget(
    current: usize,
    base_scope_count: usize,
    head_scope_count: usize,
    base_unresolved_count: usize,
    head_unresolved_count: usize,
) -> Result<usize, IdentityMismatch> {
    current
        .checked_add(1)
        .and_then(|units| units.checked_add(base_scope_count))
        .and_then(|units| units.checked_add(head_scope_count))
        .and_then(|units| units.checked_add(base_unresolved_count))
        .and_then(|units| units.checked_add(head_unresolved_count))
        .filter(|units| *units <= MAX_RELATIONSHIP_OUTPUT_UNITS)
        .ok_or(IdentityMismatch::Limit)
}

fn incompatible(reason: IdentityMismatch) -> RelationshipComparison {
    RelationshipComparison {
        comparability: Comparability::Incompatible(reason),
        edges: Vec::new(),
        base_unresolved: Vec::new(),
        head_unresolved: Vec::new(),
    }
}

#[cfg(test)]
mod decision_tests {
    use super::decision;

    #[test]
    fn classifier_reports_conservative_relationship_actions() {
        assert_eq!(
            decision::edge_revision_action(false, true, true, true, false, false),
            decision::ADDED,
        );
        assert_eq!(
            decision::edge_revision_action(true, false, true, true, false, true),
            decision::UNCERTAIN_REMOVAL,
        );
        assert_eq!(
            decision::edge_revision_action(true, false, true, true, false, false),
            decision::REMOVED,
        );
    }
}
