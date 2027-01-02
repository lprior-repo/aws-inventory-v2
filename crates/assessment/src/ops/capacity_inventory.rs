use crate::maps::graph::decision::identity_core;
#[cfg(inventory_verus)]
use crate::maps::graph::decision::identity_proofs;
#[path = "capacity_inventory/census.rs"]
mod census;
#[path = "capacity_inventory/decision.rs"]
mod decision;
#[path = "capacity_inventory/grouping.rs"]
mod grouping;

mod relationships;
mod report;
pub use relationships::{
    CapacityRelationshipCoverage, CapacityRelationshipTotal, RelationshipCoverageState,
    RelationshipMeasureTotal, UnresolvedCapacity,
};
use relationships::{
    build_relationship_coverage, build_relationship_totals, collect_memberships,
    relationship_order, unresolved_capacity, unresolved_order,
};
pub use report::{
    CapacityInventoryReport, CapacityReportError, CapacityReportRow, CapacityReportState,
};

use std::cmp::Ordering;

use inventory_core::inventory::{AccountId, Observation, Region, ResourceKey, ScopeOutcome};
use inventory_core::record::{FieldId, ValueRef};

use crate::evidence::edge::{EdgeIndex, EdgeIndexError, NativeAuthorityEvidence, ScopeEvidence};
use crate::snapshot::s02::{
    MAX_SWEEP_ACCOUNTS, MAX_SWEEP_REGIONS, ScopeCoverage, SweepCompletion, SweepSnapshot,
};
use crate::snapshot::s05::{Endpoint, EndpointEvidenceSet, ReferenceOutcome};
use crate::snapshot::s18::CompleteInventory;

pub const MAX_CAPACITY_RESOURCES: usize = 16_384;
pub const MAX_CAPACITY_RELATIONSHIPS: usize = 16_384;
pub const MAX_CAPACITY_SCOPE_ROWS: usize = MAX_SWEEP_ACCOUNTS * MAX_SWEEP_REGIONS * 2;

const EC2_KIND: &str = "AWS::EC2::CapacityReservation";
const ATHENA_KIND: &str = "AWS::Athena::CapacityReservation";
const EC2_SERVICE: &str = "ec2";
const EC2_OPERATION: &str = "DescribeCapacityReservations";
const ATHENA_SERVICE: &str = "athena";
const ATHENA_OPERATION: &str = "ListCapacityReservations";
const TOTAL_INSTANCE_COUNT: u32 = 28_151;
const AVAILABLE_INSTANCE_COUNT: u32 = 2_434;
const ALLOCATED_DPUS: u32 = 977;
const TARGET_DPUS: u32 = 27_215;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapacityUnit {
    Instances,
    Dpus,
}

impl CapacityUnit {
    const fn supported(self) -> bool {
        matches!(self, Self::Instances)
    }

    #[must_use]
    pub const fn semantics(self) -> &'static str {
        match self {
            Self::Instances => {
                "native EC2 reservation instance counts; not interchangeable compute capacity"
            }
            Self::Dpus => "native Athena DPU counts; currently unsupported by the evidence catalog",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapacityMeasure {
    TotalInstances,
    AvailableInstances,
    TargetDpus,
    AllocatedDpus,
}

impl CapacityMeasure {
    const fn for_unit(unit: CapacityUnit) -> [Self; 2] {
        match unit {
            CapacityUnit::Instances => [Self::TotalInstances, Self::AvailableInstances],
            CapacityUnit::Dpus => [Self::TargetDpus, Self::AllocatedDpus],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityCoverageState {
    Complete,
    Partial,
    Inaccessible,
    Unsupported,
    Failed,
    Unobserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityTotalState {
    Complete,
    Partial,
    Overflow,
    Unsupported,
    Unobserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapacityDirection {
    Outgoing,
    Incoming,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapacityUnknownReason {
    ConflictingResourceKey,
    MissingMeasurement(CapacityMeasure),
    InvalidMeasurement(CapacityMeasure),
    NegativeMeasurement(CapacityMeasure),
    UnresolvedRelationship,
    UnverifiedRelationship,
    AmbiguousRelationship,
    InvalidRelationship,
    InferredRelationship,
    ResourceOutsideScope,
    UnselectedCapacityScope,
    IncompleteRelationshipScope,
    UnsupportedCapacityKind,
    IncompleteCapacityCensus,
}

impl CapacityUnknownReason {
    const fn is_relationship_issue(self) -> bool {
        matches!(
            self,
            Self::UnresolvedRelationship
                | Self::UnverifiedRelationship
                | Self::AmbiguousRelationship
                | Self::InvalidRelationship
                | Self::InferredRelationship
                | Self::IncompleteRelationshipScope
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CapacityInventoryError {
    #[error("capacity inventory input exceeds its bounded limit")]
    InputLimitExceeded,
    #[error("capacity inventory allocation failed")]
    Allocation,
    #[error("capacity inventory field identifier is invalid")]
    InvalidFieldId,
    #[error("capacity inventory resource endpoint is invalid")]
    InvalidEndpoint,
    #[error("capacity inventory native operation census is missing or incomplete")]
    IncompleteCensus,
    #[error("verified inventory snapshot is incomplete")]
    IncompleteInventory,
    #[error("capacity relationship index failed: {0}")]
    EdgeIndex(#[from] EdgeIndexError),
}

map_failure!(std::collections::TryReserveError => CapacityInventoryError::Allocation);

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct CapacityScopeCoverage {
        account: AccountId => borrow &AccountId,
        region: Region => borrow &Region,
        unit: CapacityUnit => const_value,
        state: CapacityCoverageState => const_value,
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct CapacityTotal {
        account: AccountId => borrow &AccountId,
        region: Region => borrow &Region,
        unit: CapacityUnit => const_value,
        measure: CapacityMeasure => const_value,
        observed: Option<u64> => const_value,
        known_resources: usize => const_value,
        state: CapacityTotalState => const_value,
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct CapacityResource {
        key: ResourceKey => borrow &ResourceKey,
        unit: CapacityUnit => const_value,
        values: [Option<u64>; 2],
        reasons: [Option<CapacityUnknownReason>; 2],
    }
}

impl CapacityResource {
    #[must_use]
    pub const fn measure(&self, measure: CapacityMeasure) -> Option<u64> {
        match (self.unit, measure) {
            (CapacityUnit::Instances, CapacityMeasure::TotalInstances)
            | (CapacityUnit::Dpus, CapacityMeasure::TargetDpus) => {
                self.values.first().copied().flatten()
            }
            (CapacityUnit::Instances, CapacityMeasure::AvailableInstances)
            | (CapacityUnit::Dpus, CapacityMeasure::AllocatedDpus) => {
                let [_, value] = self.values;
                value
            }
            _ => None,
        }
    }

    #[must_use]
    pub const fn unknown_reason(&self, measure: CapacityMeasure) -> Option<CapacityUnknownReason> {
        match (self.unit, measure) {
            (CapacityUnit::Instances, CapacityMeasure::TotalInstances)
            | (CapacityUnit::Dpus, CapacityMeasure::TargetDpus) => {
                self.reasons.first().copied().flatten()
            }
            (CapacityUnit::Instances, CapacityMeasure::AvailableInstances)
            | (CapacityUnit::Dpus, CapacityMeasure::AllocatedDpus) => {
                let [_, reason] = self.reasons;
                reason
            }
            _ => None,
        }
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct CapacityInventory {
        coverage: Vec<CapacityScopeCoverage> => borrow &[CapacityScopeCoverage],
        relationship_coverage: Vec<CapacityRelationshipCoverage> => borrow &[CapacityRelationshipCoverage],
        resources: Vec<CapacityResource> => borrow &[CapacityResource],
        totals: Vec<CapacityTotal> => borrow &[CapacityTotal],
        relationships: Vec<CapacityRelationshipTotal> => borrow &[CapacityRelationshipTotal],
        unresolved: Vec<UnresolvedCapacity> => borrow &[UnresolvedCapacity],
        capacity_complete: bool,
        relationships_complete: bool,
        complete: bool,
    }
}

impl CapacityInventory {
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.complete
    }

    #[must_use]
    pub const fn is_capacity_complete(&self) -> bool {
        self.capacity_complete
    }

    #[must_use]
    pub const fn are_relationships_complete(&self) -> bool {
        self.relationships_complete
    }

    #[must_use]
    pub fn has_unsupported_scope(&self) -> bool {
        self.coverage
            .iter()
            .any(|row| row.state == CapacityCoverageState::Unsupported)
    }

    pub fn report(&self) -> Result<CapacityInventoryReport<'_>, CapacityReportError> {
        report::render_capacity_inventory_report(self)
    }

    #[must_use]
    pub fn total(
        &self,
        account: &AccountId,
        region: &Region,
        unit: CapacityUnit,
        measure: CapacityMeasure,
    ) -> Option<&CapacityTotal> {
        let sought = (account, region, unit, measure);
        self.totals
            .binary_search_by(|total| {
                (&total.account, &total.region, total.unit, total.measure).cmp(&sought)
            })
            .ok()
            .and_then(|index| self.totals.get(index))
    }
}

#[derive(Clone, Copy)]
struct MeasureFields {
    unit: CapacityUnit,
    fields: [FieldId; 2],
}

struct CapacityResourceBatch {
    resources: Vec<CapacityResource>,
    unresolved: Vec<UnresolvedCapacity>,
    measurement_issues: Vec<MeasurementIssue>,
    evidenced_count: usize,
    duplicate_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TotalIssue {
    account: AccountId,
    region: Region,
    unit: CapacityUnit,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct MeasurementIssue {
    account: AccountId,
    region: Region,
    unit: CapacityUnit,
    measure: CapacityMeasure,
}

#[derive(Clone)]
pub(super) struct TotalAccumulator {
    account: AccountId,
    region: Region,
    unit: CapacityUnit,
    measure: CapacityMeasure,
    value: u64,
    known_resources: usize,
    overflow: bool,
    issue: bool,
    observed: bool,
    coverage: CapacityCoverageState,
}

pub fn derive_capacity_inventory(
    observations: &[Observation],
    relationships: &[ReferenceOutcome<'_>],
    edge_scopes: &[ScopeEvidence<'_, '_>],
    snapshot: &SweepSnapshot,
) -> Result<CapacityInventory, CapacityInventoryError> {
    derive_capacity_inventory_bound(
        observations.iter(),
        relationships,
        edge_scopes,
        None,
        snapshot,
    )
}

pub fn derive_capacity_inventory_for_inventory(
    inventory: &CompleteInventory<'_>,
) -> Result<CapacityInventory, CapacityInventoryError> {
    let relationships = inventory
        .active_reference_section()
        .map_err(|_| CapacityInventoryError::IncompleteInventory)?
        .entries();
    let observations = inventory.live_observations();
    derive_capacity_inventory_bound(
        observations,
        relationships,
        &[],
        Some(inventory.endpoint_evidence()),
        inventory.verified_sweep(),
    )
}

pub fn derive_capacity_inventory_with_census(
    observations: &[Observation],
    relationships: &[ReferenceOutcome<'_>],
    edge_scopes: &[ScopeEvidence<'_, '_>],
    census: &EndpointEvidenceSet<'_>,
    snapshot: &SweepSnapshot,
) -> Result<CapacityInventory, CapacityInventoryError> {
    derive_capacity_inventory_bound(
        observations.iter(),
        relationships,
        edge_scopes,
        Some(census),
        snapshot,
    )
}

fn derive_capacity_inventory_bound<'observation>(
    observations: impl Iterator<Item = &'observation Observation> + Clone,
    relationships: &[ReferenceOutcome<'_>],
    edge_scopes: &[ScopeEvidence<'_, '_>],
    census: Option<&EndpointEvidenceSet<'_>>,
    snapshot: &SweepSnapshot,
) -> Result<CapacityInventory, CapacityInventoryError> {
    if observations
        .clone()
        .take(MAX_CAPACITY_RESOURCES + 1)
        .count()
        > MAX_CAPACITY_RESOURCES
        || relationships.len() > MAX_CAPACITY_RELATIONSHIPS
    {
        return Err(CapacityInventoryError::InputLimitExceeded);
    }
    let fields = measure_fields()?;
    let mut coverage = build_coverage(snapshot)?;
    let census_unresolved = if let Some(present_census) = census {
        let authority = NativeAuthorityEvidence::new(present_census)?;
        census::bind_capacity_census(&authority, observations.clone(), snapshot, &mut coverage)?
    } else {
        mark_capacity_census_unavailable(snapshot, &mut coverage);
        Vec::new()
    };
    let index = EdgeIndex::build_with_scope_evidence(relationships, edge_scopes)?;
    let CapacityResourceBatch {
        resources,
        mut unresolved,
        mut measurement_issues,
        evidenced_count,
        duplicate_count,
    } = unique_capacity_resources(observations, &fields, snapshot, &mut coverage)?;
    unresolved.try_reserve(census_unresolved.len())?;
    unresolved.extend(census_unresolved);
    let outcome_count = relationships
        .len()
        .checked_mul(2)
        .ok_or(CapacityInventoryError::InputLimitExceeded)?;
    unresolved.try_reserve(outcome_count)?;
    measurement_issues.try_reserve(outcome_count)?;
    let mut relationship_issues =
        crate::try_vec(outcome_count, CapacityInventoryError::Allocation)?;
    let mut measures =
        collect_resource_measures(&resources, &mut unresolved, &mut measurement_issues)?;
    let relationship_coverage = build_relationship_coverage(&resources, &index)?;
    let memberships = collect_memberships(
        &resources,
        &index,
        relationships,
        &mut unresolved,
        &mut relationship_issues,
    )?;
    unresolved.sort_unstable_by(unresolved_order);
    unresolved.dedup();
    measurement_issues.sort_unstable();
    measurement_issues.dedup();
    relationship_issues.sort_unstable();
    relationship_issues.dedup();
    measures.sort_unstable_by(measure_order);
    let totals = build_totals(snapshot, &coverage, &measures, &measurement_issues)?;
    let mut relationship_totals =
        build_relationship_totals(&memberships, &resources, &coverage, &relationship_issues)?;
    relationship_totals.sort_unstable_by(relationship_order);
    let capacity_complete = coverage
        .iter()
        .filter(|row| row.unit.supported())
        .all(|row| {
            decision::total_is_complete(row.state == CapacityCoverageState::Complete, false, false)
        })
        && totals
            .iter()
            .filter(|total| total.unit.supported())
            .all(|total| {
                decision::total_is_complete(
                    total.state == CapacityTotalState::Complete,
                    false,
                    false,
                )
            });
    let relationships_complete = relationship_coverage
        .iter()
        .all(|row| row.state() == RelationshipCoverageState::Complete)
        && unresolved.iter().all(|row| {
            decision::unresolved_relationship_retained(row.reason().is_relationship_issue(), false)
        })
        && relationship_totals
            .iter()
            .all(|total| total.state() == CapacityTotalState::Complete);
    let unsupported = coverage
        .iter()
        .any(|row| row.state == CapacityCoverageState::Unsupported);
    let projection_complete = decision::complete_scope_projection(
        snapshot.identity().completion() == SweepCompletion::Complete,
        evidenced_count,
        resources.len(),
        duplicate_count,
    );
    let complete = capacity_complete
        && relationships_complete
        && projection_complete
        && unresolved.is_empty()
        && !unsupported;
    Ok(CapacityInventory {
        coverage,
        relationship_coverage,
        resources,
        totals,
        relationships: relationship_totals,
        unresolved,
        capacity_complete,
        relationships_complete,
        complete,
    })
}

fn collect_resource_measures(
    resources: &[CapacityResource],
    unresolved: &mut Vec<UnresolvedCapacity>,
    measurement_issues: &mut Vec<MeasurementIssue>,
) -> Result<Vec<MeasureRow>, CapacityInventoryError> {
    let mut measures = Vec::new();
    reserve(
        &mut measures,
        resources
            .len()
            .checked_mul(2)
            .ok_or(CapacityInventoryError::InputLimitExceeded)?,
    )?;
    for resource in resources {
        append_resource_measures(resource, &mut measures, unresolved, measurement_issues);
    }
    Ok(measures)
}

fn mark_capacity_census_unavailable(
    snapshot: &SweepSnapshot,
    coverage: &mut [CapacityScopeCoverage],
) {
    if snapshot.identity().completion() == SweepCompletion::Complete {
        for row in coverage
            .iter_mut()
            .filter(|row| row.unit.supported() && row.state == CapacityCoverageState::Complete)
        {
            row.state = CapacityCoverageState::Partial;
        }
    }
}

fn measure_fields() -> Result<[MeasureFields; 2], CapacityInventoryError> {
    let ec2 = [
        FieldId::new(TOTAL_INSTANCE_COUNT).map_err(|_| CapacityInventoryError::InvalidFieldId)?,
        FieldId::new(AVAILABLE_INSTANCE_COUNT)
            .map_err(|_| CapacityInventoryError::InvalidFieldId)?,
    ];
    let athena = [
        FieldId::new(TARGET_DPUS).map_err(|_| CapacityInventoryError::InvalidFieldId)?,
        FieldId::new(ALLOCATED_DPUS).map_err(|_| CapacityInventoryError::InvalidFieldId)?,
    ];
    Ok([
        MeasureFields {
            unit: CapacityUnit::Instances,
            fields: ec2,
        },
        MeasureFields {
            unit: CapacityUnit::Dpus,
            fields: athena,
        },
    ])
}

fn build_coverage(
    snapshot: &SweepSnapshot,
) -> Result<Vec<CapacityScopeCoverage>, CapacityInventoryError> {
    let identity = snapshot.identity();
    let pairs = identity
        .accounts()
        .len()
        .checked_mul(identity.regions().len())
        .ok_or(CapacityInventoryError::InputLimitExceeded)?;
    let count = pairs
        .checked_mul(2)
        .ok_or(CapacityInventoryError::InputLimitExceeded)?;
    if count > MAX_CAPACITY_SCOPE_ROWS {
        return Err(CapacityInventoryError::InputLimitExceeded);
    }
    let mut rows = Vec::new();
    reserve(&mut rows, count)?;
    for account in identity.accounts() {
        for region in identity.regions() {
            for unit in [CapacityUnit::Instances, CapacityUnit::Dpus] {
                rows.push(CapacityScopeCoverage {
                    account: account.clone(),
                    region: region.clone(),
                    unit,
                    state: scope_state(snapshot, account, region, unit),
                });
            }
        }
    }
    Ok(rows)
}

fn scope_state(
    snapshot: &SweepSnapshot,
    account: &AccountId,
    region: &Region,
    unit: CapacityUnit,
) -> CapacityCoverageState {
    if !unit.supported() {
        return CapacityCoverageState::Unsupported;
    }
    if region == &Region::Global {
        return CapacityCoverageState::Unsupported;
    }
    let (service, operation) = service_operation(unit);
    let identity = snapshot.identity();
    let selected = identity
        .services()
        .iter()
        .any(|value| value.as_str() == service)
        && identity
            .operations()
            .iter()
            .any(|value| value.as_str() == operation);
    if !selected {
        return CapacityCoverageState::Unobserved;
    }
    let sought = (account, region, service, operation);
    let outcome = snapshot
        .coverage()
        .binary_search_by(|scope| {
            (
                scope.account(),
                scope.region(),
                scope.service().as_str(),
                scope.operation().as_str(),
            )
                .cmp(&sought)
        })
        .ok()
        .and_then(|index| snapshot.coverage().get(index))
        .map(ScopeCoverage::outcome);
    match outcome {
        Some(ScopeOutcome::Complete) if identity.completion() == SweepCompletion::Complete => {
            CapacityCoverageState::Complete
        }
        Some(ScopeOutcome::Complete) => CapacityCoverageState::Partial,
        Some(ScopeOutcome::Partial) => CapacityCoverageState::Partial,
        Some(ScopeOutcome::Inaccessible) => CapacityCoverageState::Inaccessible,
        Some(ScopeOutcome::Unsupported) => CapacityCoverageState::Unsupported,
        Some(ScopeOutcome::Failed) => CapacityCoverageState::Failed,
        Some(ScopeOutcome::Unobserved) | None => CapacityCoverageState::Unobserved,
    }
}

fn service_operation(unit: CapacityUnit) -> (&'static str, &'static str) {
    match unit {
        CapacityUnit::Instances => (EC2_SERVICE, EC2_OPERATION),
        CapacityUnit::Dpus => (ATHENA_SERVICE, ATHENA_OPERATION),
    }
}

fn observation_identity(observation: &Observation) -> identity_core::ResourceIdentity<'_> {
    crate::maps::graph::node_identity(observation.key())
}

fn unique_capacity_resources<'observation>(
    observations: impl Iterator<Item = &'observation Observation> + Clone,
    fields: &[MeasureFields; 2],
    snapshot: &SweepSnapshot,
    coverage: &mut [CapacityScopeCoverage],
) -> Result<CapacityResourceBatch, CapacityInventoryError> {
    let mut candidates = Vec::new();
    let mut unresolved = Vec::new();
    let mut issues = Vec::new();
    let capacity = observations.clone().count();
    reserve(&mut candidates, capacity)?;
    reserve(&mut unresolved, capacity)?;
    reserve(
        &mut issues,
        capacity
            .checked_mul(2)
            .ok_or(CapacityInventoryError::InputLimitExceeded)?,
    )?;
    for observation in observations {
        match observation.key().kind.as_str() {
            EC2_KIND => candidates.push(observation),
            ATHENA_KIND => {
                unresolved.push(unresolved_resource(
                    observation.key(),
                    Some(CapacityUnit::Dpus),
                    CapacityUnknownReason::UnsupportedCapacityKind,
                ));
            }
            _ => {}
        }
    }
    let evidenced_count = candidates.len();
    let duplicate_count =
        grouping::sort_and_count_duplicates(&mut candidates, observation_identity)
            .map_err(|_| CapacityInventoryError::InputLimitExceeded)?;
    let mut resources = Vec::new();
    reserve(&mut resources, candidates.len())?;
    let mut output = ResourceGroupOutput {
        resources: &mut resources,
        unresolved: &mut unresolved,
        issues: &mut issues,
        coverage,
    };
    for group in duplicate_groups(&candidates) {
        append_capacity_group(group?, fields, snapshot, &mut output)?;
    }
    Ok(CapacityResourceBatch {
        resources,
        unresolved,
        measurement_issues: issues,
        evidenced_count,
        duplicate_count,
    })
}

struct ResourceGroupOutput<'a> {
    resources: &'a mut Vec<CapacityResource>,
    unresolved: &'a mut Vec<UnresolvedCapacity>,
    issues: &'a mut Vec<MeasurementIssue>,
    coverage: &'a mut [CapacityScopeCoverage],
}

fn append_capacity_group(
    group: &[&Observation],
    fields: &[MeasureFields; 2],
    snapshot: &SweepSnapshot,
    output: &mut ResourceGroupOutput<'_>,
) -> Result<(), CapacityInventoryError> {
    let observation = group
        .first()
        .copied()
        .ok_or(CapacityInventoryError::InputLimitExceeded)?;
    let key = observation.key();
    let unit = CapacityUnit::Instances;
    if !scope_contains(snapshot, key) {
        output.unresolved.push(unresolved_resource(
            key,
            Some(unit),
            CapacityUnknownReason::ResourceOutsideScope,
        ));
        return Ok(());
    }
    if !selected_capacity_scope(snapshot, unit) {
        output.unresolved.push(unresolved_resource(
            key,
            Some(unit),
            CapacityUnknownReason::UnselectedCapacityScope,
        ));
        return Ok(());
    }
    if group.len() > 1 {
        set_scope_issue(output.coverage, key, unit);
    }
    if group
        .iter()
        .any(|candidate| candidate.record() != observation.record())
    {
        output.unresolved.push(unresolved_resource(
            key,
            Some(unit),
            CapacityUnknownReason::ConflictingResourceKey,
        ));
        for measure in CapacityMeasure::for_unit(unit) {
            output.issues.push(measurement_issue(key, unit, measure));
        }
        return Ok(());
    }
    let measure_fields = fields
        .iter()
        .find(|entry| entry.unit == unit)
        .ok_or(CapacityInventoryError::InvalidFieldId)?;
    let [first_field, second_field] = measure_fields.fields;
    let [first_measure, second_measure] = CapacityMeasure::for_unit(unit);
    let parsed = [
        read_measure(observation, first_field, first_measure),
        read_measure(observation, second_field, second_measure),
    ];
    let values = parsed.map(|value| value.as_ref().ok().copied());
    let reasons = parsed.map(|value| value.as_ref().err().copied());
    output.resources.push(CapacityResource {
        key: key.clone(),
        unit,
        values,
        reasons,
    });
    Ok(())
}

struct DuplicateGroups<'a, 'observation> {
    candidates: &'a [&'observation Observation],
    cursor: usize,
}

impl<'a, 'observation> Iterator for DuplicateGroups<'a, 'observation> {
    type Item = Result<&'a [&'observation Observation], CapacityInventoryError>;

    fn next(&mut self) -> Option<Self::Item> {
        let start = self.cursor;
        let observation = *self.candidates.get(start)?;
        let mut end = match start.checked_add(1) {
            Some(end) => end,
            None => return Some(Err(CapacityInventoryError::InputLimitExceeded)),
        };
        while let Some(candidate) = self.candidates.get(end) {
            if !grouping::same_resource(*candidate, observation, observation_identity) {
                break;
            }
            end = match end.checked_add(1) {
                Some(next) => next,
                None => return Some(Err(CapacityInventoryError::InputLimitExceeded)),
            };
        }
        self.cursor = end;
        Some(
            self.candidates
                .get(start..end)
                .ok_or(CapacityInventoryError::InputLimitExceeded),
        )
    }
}

fn duplicate_groups<'a, 'observation>(
    candidates: &'a [&'observation Observation],
) -> DuplicateGroups<'a, 'observation> {
    DuplicateGroups {
        candidates,
        cursor: 0,
    }
}

fn scope_contains(snapshot: &SweepSnapshot, key: &ResourceKey) -> bool {
    snapshot
        .identity()
        .accounts()
        .binary_search(&key.account)
        .is_ok()
        && snapshot
            .identity()
            .regions()
            .binary_search(&key.region)
            .is_ok()
}

fn selected_capacity_scope(snapshot: &SweepSnapshot, unit: CapacityUnit) -> bool {
    let (service, operation) = service_operation(unit);
    snapshot
        .identity()
        .services()
        .iter()
        .any(|value| value.as_str() == service)
        && snapshot
            .identity()
            .operations()
            .iter()
            .any(|value| value.as_str() == operation)
}

fn unresolved_resource(
    key: &ResourceKey,
    unit: Option<CapacityUnit>,
    reason: CapacityUnknownReason,
) -> UnresolvedCapacity {
    unresolved_capacity(key.clone(), unit, reason, None, None)
}

pub(super) fn measurement_issue(
    key: &ResourceKey,
    unit: CapacityUnit,
    measure: CapacityMeasure,
) -> MeasurementIssue {
    MeasurementIssue {
        account: key.account.clone(),
        region: key.region.clone(),
        unit,
        measure,
    }
}

pub(super) fn total_issue(key: &ResourceKey, unit: CapacityUnit) -> TotalIssue {
    TotalIssue {
        account: key.account.clone(),
        region: key.region.clone(),
        unit,
    }
}

fn read_measure(
    observation: &Observation,
    field: FieldId,
    measure: CapacityMeasure,
) -> Result<u64, CapacityUnknownReason> {
    match observation
        .record()
        .root()
        .get_field(field)
        .map_err(|_| CapacityUnknownReason::InvalidMeasurement(measure))?
    {
        None => Err(CapacityUnknownReason::MissingMeasurement(measure)),
        Some(ValueRef::Int(value)) if value >= 0 => {
            u64::try_from(value).map_err(|_| CapacityUnknownReason::InvalidMeasurement(measure))
        }
        Some(ValueRef::Int(_)) => Err(CapacityUnknownReason::NegativeMeasurement(measure)),
        Some(_) => Err(CapacityUnknownReason::InvalidMeasurement(measure)),
    }
}

fn append_resource_measures(
    resource: &CapacityResource,
    measures: &mut Vec<MeasureRow>,
    unresolved: &mut Vec<UnresolvedCapacity>,
    issues: &mut Vec<MeasurementIssue>,
) {
    for (index, measure) in CapacityMeasure::for_unit(resource.unit)
        .into_iter()
        .enumerate()
    {
        match (resource.values.get(index), resource.reasons.get(index)) {
            (Some(Some(value)), _) => measures.push(MeasureRow {
                key: resource.key.clone(),
                unit: resource.unit,
                measure,
                value: *value,
            }),
            (_, Some(Some(reason))) => {
                unresolved.push(unresolved_resource(
                    &resource.key,
                    Some(resource.unit),
                    *reason,
                ));
                issues.push(measurement_issue(&resource.key, resource.unit, measure));
            }
            _ => {
                unresolved.push(unresolved_resource(
                    &resource.key,
                    Some(resource.unit),
                    CapacityUnknownReason::InvalidMeasurement(measure),
                ));
                issues.push(measurement_issue(&resource.key, resource.unit, measure));
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MeasureRow {
    key: ResourceKey,
    unit: CapacityUnit,
    measure: CapacityMeasure,
    value: u64,
}

fn measure_order(left: &MeasureRow, right: &MeasureRow) -> Ordering {
    (
        &left.key.account,
        &left.key.region,
        left.unit,
        left.measure,
        &left.key,
    )
        .cmp(&(
            &right.key.account,
            &right.key.region,
            right.unit,
            right.measure,
            &right.key,
        ))
}

fn set_scope_issue(coverage: &mut [CapacityScopeCoverage], key: &ResourceKey, unit: CapacityUnit) {
    if let Ok(index) = coverage.binary_search_by(|row| {
        (&row.account, &row.region, row.unit).cmp(&(&key.account, &key.region, unit))
    }) && let Some(row) = coverage.get_mut(index)
        && row.state == CapacityCoverageState::Complete
    {
        row.state = CapacityCoverageState::Partial;
    }
}

fn build_totals(
    snapshot: &SweepSnapshot,
    coverage: &[CapacityScopeCoverage],
    measures: &[MeasureRow],
    issues: &[MeasurementIssue],
) -> Result<Vec<CapacityTotal>, CapacityInventoryError> {
    let axes_count = snapshot
        .identity()
        .accounts()
        .len()
        .checked_mul(snapshot.identity().regions().len())
        .and_then(|count| count.checked_mul(4))
        .ok_or(CapacityInventoryError::InputLimitExceeded)?;
    let mut accumulators = Vec::new();
    reserve(&mut accumulators, axes_count)?;
    for account in snapshot.identity().accounts() {
        for region in snapshot.identity().regions() {
            for unit in [CapacityUnit::Instances, CapacityUnit::Dpus] {
                append_total_accumulators(
                    &mut accumulators,
                    account,
                    region,
                    unit,
                    (coverage, issues),
                );
            }
        }
    }
    for row in measures {
        let Ok(index) = accumulators.binary_search_by(|total| {
            (&total.account, &total.region, total.unit, total.measure).cmp(&(
                &row.key.account,
                &row.key.region,
                row.unit,
                row.measure,
            ))
        }) else {
            continue;
        };
        let Some(total) = accumulators.get_mut(index) else {
            continue;
        };
        total.observed = true;
        total.known_resources = total
            .known_resources
            .checked_add(1)
            .ok_or(CapacityInventoryError::InputLimitExceeded)?;
        match total.value.checked_add(row.value) {
            Some(value) => total.value = value,
            None => total.overflow = true,
        }
    }
    accumulators.into_iter().map(finalize_total).collect()
}

fn append_total_accumulators(
    accumulators: &mut Vec<TotalAccumulator>,
    account: &AccountId,
    region: &Region,
    unit: CapacityUnit,
    evidence: (&[CapacityScopeCoverage], &[MeasurementIssue]),
) {
    let (coverage, issues) = evidence;
    let scope_state = coverage_state_for(coverage, account, region, unit);
    for measure in CapacityMeasure::for_unit(unit) {
        accumulators.push(TotalAccumulator {
            account: account.clone(),
            region: region.clone(),
            unit,
            measure,
            value: 0,
            known_resources: 0,
            overflow: false,
            issue: unit.supported()
                && issues
                    .binary_search(&MeasurementIssue {
                        account: account.clone(),
                        region: region.clone(),
                        unit,
                        measure,
                    })
                    .is_ok(),
            observed: false,
            coverage: scope_state,
        });
    }
}

fn finalize_total(total: TotalAccumulator) -> Result<CapacityTotal, CapacityInventoryError> {
    let state = if total.overflow {
        CapacityTotalState::Overflow
    } else if total.coverage == CapacityCoverageState::Unobserved {
        CapacityTotalState::Unobserved
    } else if total.coverage == CapacityCoverageState::Unsupported {
        CapacityTotalState::Unsupported
    } else if total.coverage != CapacityCoverageState::Complete || total.issue {
        CapacityTotalState::Partial
    } else {
        CapacityTotalState::Complete
    };
    let observed = match state {
        CapacityTotalState::Overflow
        | CapacityTotalState::Unsupported
        | CapacityTotalState::Unobserved => None,
        CapacityTotalState::Partial if !total.observed => None,
        CapacityTotalState::Complete | CapacityTotalState::Partial => Some(total.value),
    };
    Ok(CapacityTotal {
        account: total.account,
        region: total.region,
        unit: total.unit,
        measure: total.measure,
        observed,
        known_resources: total.known_resources,
        state,
    })
}

pub(super) fn coverage_state_for(
    coverage: &[CapacityScopeCoverage],
    account: &AccountId,
    region: &Region,
    unit: CapacityUnit,
) -> CapacityCoverageState {
    coverage
        .binary_search_by(|row| (&row.account, &row.region, row.unit).cmp(&(account, region, unit)))
        .ok()
        .and_then(|index| coverage.get(index))
        .map_or(CapacityCoverageState::Unobserved, |row| row.state)
}

pub(super) fn endpoint(key: &ResourceKey) -> Result<Endpoint<'_>, CapacityInventoryError> {
    Endpoint::new(
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
    .map_err(|_| CapacityInventoryError::InvalidEndpoint)
}

pub(super) fn reserve<T>(values: &mut Vec<T>, count: usize) -> Result<(), CapacityInventoryError> {
    values
        .try_reserve_exact(count)
        .map_err(|_| CapacityInventoryError::Allocation)
}
