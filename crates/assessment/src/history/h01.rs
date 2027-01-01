use inventory_core::{
    catalog::runtime::{Emission, RuntimeCatalog},
    inventory::{Edge, Observation, Region, Relation, ResourceKey, ScopeKey, ScopeOutcome},
    record::{FieldId, ValueKind, selected_content_hash},
};
use inventory_fleet_core::Partition;
use std::collections::{BTreeMap, BTreeSet};

#[path = "h01/decision.rs"]
mod decision;
#[cfg(inventory_verus)]
#[path = "h01/verus_proofs.rs"]
mod verus_proofs;

pub const MAX_HISTORY_OBSERVATIONS: usize = 16_384;
pub const MAX_HISTORY_EDGES: usize = 1_000_000;
pub const MAX_FIELDS_PER_SNAPSHOT: usize = 256;
pub const MAX_HISTORY_SNAPSHOTS: usize = 256;
const MAX_HISTORY_FIELD_COMPARISONS: usize = 262_144;
const MAX_HISTORY_CHANGE_RESULTS: usize = 1_048_576;
pub const MAX_SCOPES_PER_SNAPSHOT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completeness {
    Complete,
    Partial,
    Unavailable,
}

impl Completeness {
    const fn complete(self) -> bool {
        matches!(self, Self::Complete)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change<T> {
    Added(T),
    Removed(T),
    UncertainRemoval(T),
    Changed(T, T),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comparability {
    Comparable,
    Incompatible(IdentityMismatch),
}

pub use decision::IdentityMismatch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldChange {
    pub resource: ResourceKey,
    pub field: FieldId,
    pub change: Change<SemanticValue>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticValue {
    pub kind: ValueKind,
    pub fingerprint: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryComparison {
    pub comparability: Comparability,
    pub resources: Vec<Change<ResourceKey>>,
    pub fields: Vec<FieldChange>,
    pub edges: Vec<Change<Edge>>,
    pub fields_compared: BTreeSet<FieldId>,
    pub scope_fields_compared: BTreeMap<ScopeKey, BTreeSet<FieldId>>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HistoryComparisonError {
    #[error("history contains too many snapshots")]
    TooManySnapshots,
    #[error("snapshot pair at index {base_index} is incompatible: {reason:?}")]
    IncompatiblePair {
        base_index: usize,
        reason: IdentityMismatch,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentitySchema {
    pub version: u16,
    pub identity_fields: BTreeSet<FieldId>,
}

#[derive(Clone, Debug)]
pub struct Snapshot<'a> {
    pub partition: Partition,
    pub identity_schema: IdentitySchema,
    pub selected_scopes: BTreeSet<ScopeKey>,
    pub catalog_digest: [u8; 32],
    pub snapshot_complete: Completeness,
    pub field_completeness: BTreeMap<FieldId, Completeness>,
    pub scope_field_completeness: BTreeMap<ScopeKey, BTreeMap<FieldId, Completeness>>,
    pub edge_completeness: Completeness,
    pub scopes: BTreeMap<ScopeKey, ScopeOutcome>,
    pub observations: &'a [Observation],
    pub edges: &'a [Edge],
}

pub fn compare_snapshots<'a>(
    base: &Snapshot<'a>,
    head: &Snapshot<'a>,
    base_catalog: &RuntimeCatalog<'_>,
    head_catalog: &RuntimeCatalog<'_>,
) -> HistoryComparison {
    let Some(reason) = incompatibility(base, head, base_catalog, head_catalog) else {
        return match compare_compatible(base, head, base_catalog) {
            Ok(comparison) => comparison,
            Err(reason) => incompatible_comparison(reason),
        };
    };
    incompatible_comparison(reason)
}

pub fn compare_snapshot_history(
    snapshots: &[Snapshot<'_>],
    catalog: &RuntimeCatalog<'_>,
) -> Result<Vec<HistoryComparison>, HistoryComparisonError> {
    if snapshots.len() > MAX_HISTORY_SNAPSHOTS {
        return Err(HistoryComparisonError::TooManySnapshots);
    }
    let Some(capacity) = snapshots.len().checked_sub(1) else {
        return Ok(Vec::new());
    };
    snapshots
        .iter()
        .zip(snapshots.iter().skip(1))
        .enumerate()
        .try_fold(
            (Vec::with_capacity(capacity), 0usize),
            |(mut comparisons, accumulated_work), (base_index, (base, head))| {
                if let Some(reason) = incompatibility(base, head, catalog, catalog) {
                    return Err(HistoryComparisonError::IncompatiblePair { base_index, reason });
                }
                let pair_work = history_change_bound(base, head).ok_or(
                    HistoryComparisonError::IncompatiblePair {
                        base_index,
                        reason: IdentityMismatch::Limit,
                    },
                )?;
                let total_work = accumulated_work
                    .checked_add(pair_work)
                    .filter(|work| *work <= MAX_HISTORY_CHANGE_RESULTS)
                    .ok_or(HistoryComparisonError::IncompatiblePair {
                        base_index,
                        reason: IdentityMismatch::Limit,
                    })?;
                let comparison = compare_compatible(base, head, catalog).map_err(|reason| {
                    HistoryComparisonError::IncompatiblePair { base_index, reason }
                })?;
                comparisons.push(comparison);
                Ok((comparisons, total_work))
            },
        )
        .map(|(comparisons, _)| comparisons)
}

fn history_change_bound(base: &Snapshot<'_>, head: &Snapshot<'_>) -> Option<usize> {
    let field_comparisons = comparable_scope_field_count(base, head)?
        .checked_mul(base.observations.len().max(head.observations.len()))?;
    let base_scope_fields = base
        .scope_field_completeness
        .values()
        .try_fold(0usize, |total, fields| total.checked_add(fields.len()))?;
    let head_scope_fields = head
        .scope_field_completeness
        .values()
        .try_fold(0usize, |total, fields| total.checked_add(fields.len()))?;
    base.observations
        .len()
        .checked_add(head.observations.len())?
        .checked_add(base.edges.len())?
        .checked_add(head.edges.len())?
        .checked_add(base.selected_scopes.len())?
        .checked_add(head.selected_scopes.len())?
        .checked_add(base_scope_fields)?
        .checked_add(head_scope_fields)?
        .checked_add(field_comparisons)
}

pub fn publish_snapshot_history(
    snapshots: &[Snapshot<'_>],
    catalog: &RuntimeCatalog<'_>,
    published: &mut Option<Vec<HistoryComparison>>,
) -> Result<(), HistoryComparisonError> {
    *published = None;
    let comparisons = compare_snapshot_history(snapshots, catalog)?;
    *published = Some(comparisons);
    Ok(())
}

fn incompatible_comparison(reason: IdentityMismatch) -> HistoryComparison {
    HistoryComparison {
        comparability: Comparability::Incompatible(reason),
        resources: Vec::new(),
        fields: Vec::new(),
        edges: Vec::new(),
        fields_compared: BTreeSet::new(),
        scope_fields_compared: BTreeMap::new(),
    }
}

fn incompatibility(
    base: &Snapshot<'_>,
    head: &Snapshot<'_>,
    base_catalog: &RuntimeCatalog<'_>,
    head_catalog: &RuntimeCatalog<'_>,
) -> Option<IdentityMismatch> {
    validate_snapshot_comparability(base, head, base_catalog, head_catalog)
        .err()
        .or_else(|| comparison_exceeds_field_limit(base, head).then_some(IdentityMismatch::Limit))
}

pub(super) fn validate_snapshot_comparability(
    base: &Snapshot<'_>,
    head: &Snapshot<'_>,
    base_catalog: &RuntimeCatalog<'_>,
    head_catalog: &RuntimeCatalog<'_>,
) -> Result<(), IdentityMismatch> {
    if snapshot_exceeds_limits(base) || snapshot_exceeds_limits(head) {
        return Err(IdentityMismatch::Limit);
    }
    if let Some(reason) = identity_mismatch(base, head, base_catalog, head_catalog) {
        return Err(reason);
    }
    if !snapshot_partition_scopes_valid(base) || !snapshot_partition_scopes_valid(head) {
        return Err(IdentityMismatch::Partition);
    }
    if !snapshot_scope_evidence_valid(base, base_catalog)
        || !snapshot_scope_evidence_valid(head, head_catalog)
    {
        return Err(IdentityMismatch::ScopeSelection);
    }
    if duplicate_observation_ids(base.observations) || duplicate_observation_ids(head.observations)
    {
        return Err(IdentityMismatch::DuplicateStableId);
    }
    Ok(())
}

fn partition_identity(partition: Partition) -> decision::PartitionIdentity {
    match partition {
        Partition::Aws => decision::PartitionIdentity::Aws,
        Partition::AwsCn => decision::PartitionIdentity::AwsCn,
        Partition::AwsUsGov => decision::PartitionIdentity::AwsUsGov,
    }
}

fn identity_mismatch(
    base: &Snapshot<'_>,
    head: &Snapshot<'_>,
    base_catalog: &RuntimeCatalog<'_>,
    head_catalog: &RuntimeCatalog<'_>,
) -> Option<IdentityMismatch> {
    let facts = decision::ComparisonIdentityFacts {
        base_partition: partition_identity(base.partition),
        head_partition: partition_identity(head.partition),
        schemas_match: base.identity_schema == head.identity_schema,
        scopes_match: base.selected_scopes == head.selected_scopes,
        catalogs_match: base.catalog_digest == head.catalog_digest
            && base.catalog_digest == *base_catalog.source_digest()
            && head.catalog_digest == *head_catalog.source_digest()
            && base_catalog.source_digest() == head_catalog.source_digest(),
        base_admitted: snapshot_admitted(base),
        head_admitted: snapshot_admitted(head),
    };
    decision::comparison_rejection_code(facts)
}

fn snapshot_exceeds_limits(snapshot: &Snapshot<'_>) -> bool {
    snapshot.observations.len() > MAX_HISTORY_OBSERVATIONS
        || snapshot.edges.len() > MAX_HISTORY_EDGES
        || snapshot.field_completeness.len() > MAX_FIELDS_PER_SNAPSHOT
        || snapshot.scope_field_completeness.len() > MAX_SCOPES_PER_SNAPSHOT
        || snapshot
            .scope_field_completeness
            .values()
            .any(|fields| fields.len() > MAX_FIELDS_PER_SNAPSHOT)
        || snapshot
            .scope_field_completeness
            .keys()
            .any(|scope| !snapshot.selected_scopes.contains(scope))
        || snapshot
            .selected_scopes
            .iter()
            .any(|scope| !snapshot.scope_field_completeness.contains_key(scope))
        || snapshot.identity_schema.identity_fields.len() > MAX_FIELDS_PER_SNAPSHOT
        || snapshot.selected_scopes.len() > MAX_SCOPES_PER_SNAPSHOT
        || snapshot.scopes.len() > MAX_SCOPES_PER_SNAPSHOT
        || snapshot
            .scopes
            .keys()
            .any(|scope| !snapshot.selected_scopes.contains(scope))
}

fn snapshot_admitted(snapshot: &Snapshot<'_>) -> bool {
    snapshot.snapshot_complete != Completeness::Unavailable
        && !snapshot.selected_scopes.is_empty()
        && snapshot.scopes.len() == snapshot.selected_scopes.len()
        && snapshot
            .scopes
            .keys()
            .all(|scope| snapshot.selected_scopes.contains(scope))
        && snapshot.selected_scopes.iter().all(|scope| {
            matches!(
                snapshot.scopes.get(scope),
                Some(ScopeOutcome::Complete | ScopeOutcome::Partial)
            )
        })
}

fn snapshot_partition_scopes_valid(snapshot: &Snapshot<'_>) -> bool {
    snapshot
        .selected_scopes
        .iter()
        .all(|scope| match scope.region() {
            Region::Global => decision::scope_region_admitted(true, false),
            Region::Regional(region) => decision::scope_region_admitted(
                false,
                snapshot.partition.accepts_region(region.as_str()),
            ),
        })
}

fn snapshot_scope_evidence_valid(snapshot: &Snapshot<'_>, catalog: &RuntimeCatalog<'_>) -> bool {
    let selected_scopes_registered = snapshot
        .selected_scopes
        .iter()
        .all(|scope| scope_is_registered(scope, catalog));
    if !selected_scopes_registered {
        return false;
    }
    let resource_within_scope = |resource: &ResourceKey| {
        snapshot.selected_scopes.iter().any(|scope| {
            scope.account() == &resource.account
                && scope.region() == &resource.region
                && scope_emits_kind(scope, catalog, &resource.kind)
        })
    };
    snapshot
        .observations
        .iter()
        .all(|observation| resource_within_scope(observation.key()))
        && snapshot
            .edges
            .iter()
            .all(|edge| resource_within_scope(&edge.from))
}

fn scope_is_registered(scope: &ScopeKey, catalog: &RuntimeCatalog<'_>) -> bool {
    let Some(plan) = catalog.lookup(scope.service().as_str(), scope.operation().as_str()) else {
        return false;
    };
    match scope.branch() {
        Some(discriminator) => plan
            .branches()
            .iter()
            .any(|branch| branch.discriminator == discriminator),
        None => plan.branches().is_empty(),
    }
}

pub(super) fn scope_emits_kind(
    scope: &ScopeKey,
    catalog: &RuntimeCatalog<'_>,
    kind: &inventory_core::inventory::Kind,
) -> bool {
    let Some(plan) = catalog.lookup(scope.service().as_str(), scope.operation().as_str()) else {
        return false;
    };
    let branch = match scope.branch() {
        Some(discriminator) => {
            let Some(branch) = plan
                .branches()
                .iter()
                .find(|branch| branch.discriminator == discriminator)
            else {
                return false;
            };
            Some(branch)
        }
        None if plan.branches().is_empty() => None,
        None => return false,
    };
    plan.effective_emission(branch) == Emission::EmitMetadata
        && plan
            .resource_emissions()
            .iter()
            .any(|emission| emission.emits_kind(kind))
}

fn duplicate_observation_ids(observations: &[Observation]) -> bool {
    let mut seen = BTreeSet::new();
    observations
        .iter()
        .any(|observation| !seen.insert(observation.key()))
}

fn comparison_exceeds_field_limit(base: &Snapshot<'_>, head: &Snapshot<'_>) -> bool {
    comparable_scope_field_count(base, head)
        .and_then(|fields| fields.checked_mul(base.observations.len()))
        .is_none_or(|comparisons| comparisons > MAX_HISTORY_FIELD_COMPARISONS)
}

fn compare_compatible(
    base: &Snapshot<'_>,
    head: &Snapshot<'_>,
    base_catalog: &RuntimeCatalog<'_>,
) -> Result<HistoryComparison, IdentityMismatch> {
    let base_resources = observation_index(base.observations);
    let head_resources = observation_index(head.observations);
    let comparable_scope_fields = comparable_scope_fields(base, head);
    let fields_compared = comparable_fields(base, head);
    let resources = compare_resources(
        &base_resources,
        &head_resources,
        snapshot_complete(base),
        snapshot_complete(head),
    );
    let fields = compare_fields(
        &comparable_scope_fields,
        &base_resources,
        &head_resources,
        snapshot_complete(head),
        base_catalog,
    )?;
    let edges = compare_edges(base, head);
    Ok(HistoryComparison {
        comparability: Comparability::Comparable,
        resources,
        fields,
        edges,
        fields_compared,
        scope_fields_compared: comparable_scope_fields,
    })
}

fn observation_index(observations: &[Observation]) -> BTreeMap<&ResourceKey, &Observation> {
    observations
        .iter()
        .map(|observation| (observation.key(), observation))
        .collect()
}

fn compare_resources<'a>(
    base: &BTreeMap<&'a ResourceKey, &'a Observation>,
    head: &BTreeMap<&'a ResourceKey, &'a Observation>,
    base_complete: bool,
    head_complete: bool,
) -> Vec<Change<ResourceKey>> {
    base.keys()
        .chain(head.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|key| {
            let base_contains = base.contains_key(key);
            let head_contains = head.contains_key(key);
            if decision::resource_addition_admitted(base_contains, head_contains, base_complete) {
                Some(Change::Added(key.clone()))
            } else if decision::resource_removal_admitted(
                base_contains,
                head_contains,
                head_complete,
            ) {
                Some(Change::Removed(key.clone()))
            } else if decision::resource_removal_uncertain(
                base_contains,
                head_contains,
                head_complete,
            ) {
                Some(Change::UncertainRemoval(key.clone()))
            } else {
                None
            }
        })
        .collect()
}

fn comparable_scope_fields(
    base: &Snapshot<'_>,
    head: &Snapshot<'_>,
) -> BTreeMap<ScopeKey, BTreeSet<FieldId>> {
    base.selected_scopes
        .iter()
        .map(|scope| {
            let fields = base
                .field_completeness
                .keys()
                .filter(|field| scope_field_is_comparable(base, head, scope, **field))
                .copied()
                .collect();
            (scope.clone(), fields)
        })
        .collect()
}

fn comparable_scope_field_count(base: &Snapshot<'_>, head: &Snapshot<'_>) -> Option<usize> {
    base.selected_scopes
        .iter()
        .try_fold(0usize, |total, scope| {
            let count = base
                .field_completeness
                .keys()
                .filter(|field| scope_field_is_comparable(base, head, scope, **field))
                .count();
            total.checked_add(count)
        })
}

fn comparable_fields(base: &Snapshot<'_>, head: &Snapshot<'_>) -> BTreeSet<FieldId> {
    comparable_scope_fields(base, head)
        .into_values()
        .flatten()
        .collect()
}

fn scope_field_is_comparable(
    base: &Snapshot<'_>,
    head: &Snapshot<'_>,
    scope: &ScopeKey,
    field: FieldId,
) -> bool {
    let base_scope_status = base
        .scope_field_completeness
        .get(scope)
        .and_then(|fields| fields.get(&field));
    let head_scope_status = head
        .scope_field_completeness
        .get(scope)
        .and_then(|fields| fields.get(&field));
    let scope_admitted =
        base.selected_scopes.contains(scope) && head.selected_scopes.contains(scope);
    let base_complete = base
        .field_completeness
        .get(&field)
        .is_some_and(|status| status.complete())
        && base_scope_status.is_some_and(|status| status.complete());
    let head_complete = head
        .field_completeness
        .get(&field)
        .is_some_and(|status| status.complete())
        && head_scope_status.is_some_and(|status| status.complete());
    decision::scope_field_projection_admitted(
        scope_admitted,
        decision::field_projection_admitted(
            base_complete && head_complete,
            true,
            decision::field_is_comparable(
                field.value(),
                field.value(),
                base_complete,
                head_complete,
            ),
        ),
    )
}

fn resource_matches_scope(
    resource: &ResourceKey,
    scope: &ScopeKey,
    catalog: &RuntimeCatalog<'_>,
) -> bool {
    let same_scope = scope.account() == &resource.account && scope.region() == &resource.region;
    decision::resource_emission_admitted(
        scope_emits_kind(scope, catalog, &resource.kind),
        same_scope,
    )
}

fn fields_for_resource(
    resource: &ResourceKey,
    comparable_scope_fields: &BTreeMap<ScopeKey, BTreeSet<FieldId>>,
    catalog: &RuntimeCatalog<'_>,
) -> BTreeSet<FieldId> {
    let mut applicable = comparable_scope_fields
        .iter()
        .filter(|(scope, _)| resource_matches_scope(resource, scope, catalog));
    let Some((_, first_fields)) = applicable.next() else {
        return BTreeSet::new();
    };
    let mut fields = first_fields.clone();
    applicable.for_each(|(_, scope_fields)| {
        fields.retain(|field| scope_fields.contains(field));
    });
    fields
}

fn compare_fields(
    comparable_scope_fields: &BTreeMap<ScopeKey, BTreeSet<FieldId>>,
    base: &BTreeMap<&ResourceKey, &Observation>,
    head: &BTreeMap<&ResourceKey, &Observation>,
    head_complete: bool,
    catalog: &RuntimeCatalog<'_>,
) -> Result<Vec<FieldChange>, IdentityMismatch> {
    base.iter()
        .try_fold(Vec::new(), |mut changes, (resource, before)| {
            let fields = fields_for_resource(resource, comparable_scope_fields, catalog);
            fields.iter().try_for_each(|field| {
                let before_value = semantic_value(before, *field)?;
                let after = head.get(resource).copied();
                let change = match (before_value, after) {
                    (Some(present_before_value), None) if head_complete => {
                        Some(Change::Removed(present_before_value))
                    }
                    (Some(present_before_value), None) => {
                        Some(Change::UncertainRemoval(present_before_value))
                    }
                    (Some(present_before_value), Some(present_after)) => {
                        match semantic_value(present_after, *field)? {
                            Some(after_value) if after_value != present_before_value => {
                                Some(Change::Changed(present_before_value, after_value))
                            }
                            Some(_) => None,
                            None => Some(Change::Removed(present_before_value)),
                        }
                    }
                    (None, Some(present_after)) => {
                        let after_value = semantic_value(present_after, *field)?;
                        if decision::field_value_addition_admitted(
                            true,
                            false,
                            after_value.is_some(),
                        ) {
                            after_value.map(Change::Added)
                        } else {
                            None
                        }
                    }
                    (None, None) => None,
                };
                if let Some(present_change) = change {
                    changes.push(FieldChange {
                        resource: (*resource).clone(),
                        field: *field,
                        change: present_change,
                    });
                }
                Ok(())
            })?;
            Ok(changes)
        })
}

fn semantic_value(
    observation: &Observation,
    field: FieldId,
) -> Result<Option<SemanticValue>, IdentityMismatch> {
    let value = observation
        .record()
        .root()
        .get_field(field)
        .map_err(|_| IdentityMismatch::Record)?;
    value
        .map(|item_value| {
            let fingerprint =
                selected_content_hash(item_value).map_err(|_| IdentityMismatch::Record)?;
            Ok(SemanticValue {
                kind: item_value.kind(),
                fingerprint: *fingerprint.as_bytes(),
            })
        })
        .transpose()
}

fn compare_edges(base: &Snapshot<'_>, head: &Snapshot<'_>) -> Vec<Change<Edge>> {
    if !decision::edge_deltas_admitted(
        base.edge_completeness.complete(),
        head.edge_completeness.complete(),
    ) {
        return Vec::new();
    }
    let before = edge_index(base.edges);
    let after = edge_index(head.edges);
    let mut changes = Vec::new();
    before.iter().for_each(|(key, (edge, count))| {
        let after_count = after.get(key).map_or(0, |(_, after_count)| *after_count);
        if *count > after_count {
            changes.extend(
                std::iter::repeat_with(|| Change::Removed((*edge).clone()))
                    .take(count.saturating_sub(after_count)),
            );
        }
    });
    after.iter().for_each(|(key, (edge, count))| {
        let before_count = before.get(key).map_or(0, |(_, before_count)| *before_count);
        if *count > before_count {
            changes.extend(
                std::iter::repeat_with(|| Change::Added((*edge).clone()))
                    .take(count.saturating_sub(before_count)),
            );
        }
    });
    changes
}

fn edge_index(
    edges: &[Edge],
) -> BTreeMap<(&ResourceKey, &ResourceKey, &Relation, u8), (&Edge, usize)> {
    let mut index = BTreeMap::new();
    edges.iter().for_each(|edge| {
        let source = match edge.source {
            inventory_core::inventory::EdgeSource::Model => 0,
            inventory_core::inventory::EdgeSource::ReviewedRule => 1,
            inventory_core::inventory::EdgeSource::InferredExact => 2,
        };
        let entry = index
            .entry((&edge.from, &edge.to, &edge.relation, source))
            .or_insert((edge, 0usize));
        entry.1 = entry.1.saturating_add(1);
    });
    index
}

fn snapshot_complete(snapshot: &Snapshot<'_>) -> bool {
    snapshot.snapshot_complete == Completeness::Complete
        && snapshot
            .selected_scopes
            .iter()
            .all(|scope| snapshot.scopes.get(scope) == Some(&ScopeOutcome::Complete))
}
