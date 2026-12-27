use std::cmp::Ordering;

use inventory_core::inventory::{AccountId, EdgeSource, Region, Relation, ResourceKey};

use super::{
    CapacityCoverageState, CapacityDirection, CapacityInventoryError, CapacityMeasure,
    CapacityResource, CapacityTotalState, CapacityUnit, CapacityUnknownReason, TotalIssue,
    coverage_state_for, reserve, total_issue,
};
use crate::evidence::edge::{EdgeIndex, ScopeState};
use crate::snapshot::s05::{
    Endpoint, EvidenceEdge, ReferenceOutcome, Resolution, ResolutionStatus,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationshipCoverageState {
    Complete,
    Partial,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapacityRelationshipCoverage {
    resource: ResourceKey,
    state: RelationshipCoverageState,
}

impl CapacityRelationshipCoverage {
    pub fn resource(&self) -> &ResourceKey {
        &self.resource
    }

    pub const fn state(&self) -> RelationshipCoverageState {
        self.state
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedCapacity {
    resource: ResourceKey,
    unit: Option<CapacityUnit>,
    reason: CapacityUnknownReason,
    relation: Option<Relation>,
    resolution: Option<ResolutionStatus>,
}

pub(super) fn unresolved_capacity(
    resource: ResourceKey,
    unit: Option<CapacityUnit>,
    reason: CapacityUnknownReason,
    relation: Option<Relation>,
    resolution: Option<ResolutionStatus>,
) -> UnresolvedCapacity {
    UnresolvedCapacity {
        resource,
        unit,
        reason,
        relation,
        resolution,
    }
}

impl UnresolvedCapacity {
    pub fn resource(&self) -> &ResourceKey {
        &self.resource
    }

    pub const fn reason(&self) -> CapacityUnknownReason {
        self.reason
    }

    pub const fn unit(&self) -> Option<CapacityUnit> {
        self.unit
    }

    pub fn relation(&self) -> Option<&Relation> {
        self.relation.as_ref()
    }

    pub const fn resolution(&self) -> Option<ResolutionStatus> {
        self.resolution
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapacityRelationshipTotal {
    account: AccountId,
    region: Region,
    unit: CapacityUnit,
    relationship: Relation,
    related: ResourceKey,
    direction: CapacityDirection,
    provenance: Vec<EdgeSource>,
    members: Vec<ResourceKey>,
    measures: [RelationshipMeasureTotal; 2],
    state: CapacityTotalState,
}

impl CapacityRelationshipTotal {
    pub fn account(&self) -> &AccountId {
        &self.account
    }

    pub fn region(&self) -> &Region {
        &self.region
    }

    pub const fn unit(&self) -> CapacityUnit {
        self.unit
    }

    pub fn relationship(&self) -> &Relation {
        &self.relationship
    }

    pub fn related(&self) -> &ResourceKey {
        &self.related
    }

    pub const fn direction(&self) -> CapacityDirection {
        self.direction
    }

    pub fn provenance(&self) -> &[EdgeSource] {
        &self.provenance
    }

    pub fn members(&self) -> &[ResourceKey] {
        &self.members
    }

    pub fn measures(&self) -> &[RelationshipMeasureTotal; 2] {
        &self.measures
    }

    pub const fn state(&self) -> CapacityTotalState {
        self.state
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelationshipMeasureTotal {
    measure: CapacityMeasure,
    observed: Option<u64>,
    known_resources: usize,
    state: CapacityTotalState,
}

impl RelationshipMeasureTotal {
    pub const fn measure(&self) -> CapacityMeasure {
        self.measure
    }

    pub const fn observed(&self) -> Option<u64> {
        self.observed
    }

    pub const fn known_resources(&self) -> usize {
        self.known_resources
    }

    pub const fn state(&self) -> CapacityTotalState {
        self.state
    }
}

#[derive(Clone)]
pub(super) struct Membership {
    resource: ResourceKey,
    related: ResourceKey,
    unit: CapacityUnit,
    relation: Relation,
    direction: CapacityDirection,
    provenance: EdgeSource,
}

pub(super) fn collect_memberships(
    resources: &[CapacityResource],
    index: &EdgeIndex<'_, '_, '_>,
    relationships: &[ReferenceOutcome<'_>],
    unresolved: &mut Vec<UnresolvedCapacity>,
    issues: &mut Vec<TotalIssue>,
) -> Result<Vec<Membership>, CapacityInventoryError> {
    let reserve_count = relationships.len();
    let mut memberships = Vec::new();
    reserve(
        &mut memberships,
        reserve_count
            .checked_mul(2)
            .ok_or(CapacityInventoryError::InputLimitExceeded)?,
    )?;
    for resource in resources {
        let source = super::endpoint(&resource.key)?;
        for outcome in index.forward(source) {
            if outcome.from() == source {
                append_membership_or_unresolved(
                    resource,
                    outcome,
                    index,
                    CapacityDirection::Outgoing,
                    &mut memberships,
                    unresolved,
                    issues,
                )?;
            }
        }
        for reverse in index.reverse(source) {
            let outcome = reverse.outcome();
            if outcome.from() != source && claimed_target_contains(outcome, source) {
                append_membership_or_unresolved(
                    resource,
                    outcome,
                    index,
                    CapacityDirection::Incoming,
                    &mut memberships,
                    unresolved,
                    issues,
                )?;
            }
        }
    }
    memberships.sort_unstable_by(membership_order);
    memberships.dedup_by(|left, right| {
        left.resource == right.resource
            && left.related == right.related
            && left.unit == right.unit
            && left.relation == right.relation
            && left.direction == right.direction
            && left.provenance == right.provenance
    });
    Ok(memberships)
}

fn append_membership_or_unresolved(
    resource: &CapacityResource,
    outcome: &ReferenceOutcome<'_>,
    index: &EdgeIndex<'_, '_, '_>,
    direction: CapacityDirection,
    memberships: &mut Vec<Membership>,
    unresolved: &mut Vec<UnresolvedCapacity>,
    issues: &mut Vec<TotalIssue>,
) -> Result<(), CapacityInventoryError> {
    if let Some(edge) = outcome.edge() {
        if edge.provenance() == EdgeSource::InferredExact {
            unresolved.push(UnresolvedCapacity {
                resource: resource.key.clone(),
                unit: Some(resource.unit),
                reason: CapacityUnknownReason::InferredRelationship,
                relation: Relation::parse(outcome.relation()).ok(),
                resolution: Some(outcome.resolution()),
            });
            issues.push(total_issue(&resource.key, resource.unit));
            return Ok(());
        }
        let resource_scope = index
            .neighborhood(super::endpoint(&resource.key)?)
            .scope_state();
        let from_scope = index.neighborhood(edge.from()).scope_state();
        let to_scope = index.neighborhood(edge.to()).scope_state();
        if resource_scope != ScopeState::Complete
            || from_scope != ScopeState::Complete
            || to_scope != ScopeState::Complete
        {
            issues.push(total_issue(&resource.key, resource.unit));
        }
        append_verified_membership(resource, edge, direction, memberships, unresolved, issues)?;
    } else {
        append_unresolved_claim(resource, outcome, unresolved, issues);
    }
    Ok(())
}

fn append_verified_membership(
    resource: &CapacityResource,
    edge: EvidenceEdge<'_>,
    direction: CapacityDirection,
    memberships: &mut Vec<Membership>,
    unresolved: &mut Vec<UnresolvedCapacity>,
    issues: &mut Vec<TotalIssue>,
) -> Result<(), CapacityInventoryError> {
    let from = edge
        .from()
        .resource_key()
        .map_err(|_| CapacityInventoryError::InvalidEndpoint)?;
    let to = edge
        .to()
        .resource_key()
        .map_err(|_| CapacityInventoryError::InvalidEndpoint)?;
    let provenance = edge.provenance();
    let relation = match Relation::parse(edge.relation()) {
        Ok(relation) => relation,
        Err(_) => {
            unresolved.push(UnresolvedCapacity {
                resource: resource.key.clone(),
                unit: Some(resource.unit),
                reason: CapacityUnknownReason::InvalidRelationship,
                relation: None,
                resolution: Some(ResolutionStatus::VerifiedResolved),
            });
            issues.push(total_issue(&resource.key, resource.unit));
            return Ok(());
        }
    };
    let related = match direction {
        CapacityDirection::Outgoing if from == resource.key => to,
        CapacityDirection::Incoming if to == resource.key => from,
        _ => {
            unresolved.push(UnresolvedCapacity {
                resource: resource.key.clone(),
                unit: Some(resource.unit),
                reason: CapacityUnknownReason::InvalidRelationship,
                relation: Some(relation),
                resolution: Some(ResolutionStatus::VerifiedResolved),
            });
            issues.push(total_issue(&resource.key, resource.unit));
            return Ok(());
        }
    };
    memberships.push(Membership {
        resource: resource.key.clone(),
        related,
        unit: resource.unit,
        relation,
        direction,
        provenance,
    });
    Ok(())
}

fn claimed_target_contains(outcome: &ReferenceOutcome<'_>, endpoint: Endpoint<'_>) -> bool {
    match outcome.claimed_resolution() {
        Resolution::Resolved(target) => *target == endpoint,
        Resolution::Ambiguous(candidates) => candidates.contains(&endpoint),
        Resolution::Unresolved => false,
    }
}

fn append_unresolved_claim(
    resource: &CapacityResource,
    outcome: &ReferenceOutcome<'_>,
    unresolved: &mut Vec<UnresolvedCapacity>,
    issues: &mut Vec<TotalIssue>,
) {
    let resolution = outcome.resolution();
    let reason = match resolution {
        ResolutionStatus::Unresolved => CapacityUnknownReason::UnresolvedRelationship,
        ResolutionStatus::UnverifiedClaim => CapacityUnknownReason::UnverifiedRelationship,
        ResolutionStatus::VerifiedAmbiguous => CapacityUnknownReason::AmbiguousRelationship,
        ResolutionStatus::VerifiedResolved => CapacityUnknownReason::UnverifiedRelationship,
    };
    unresolved.push(UnresolvedCapacity {
        resource: resource.key.clone(),
        unit: Some(resource.unit),
        reason,
        relation: Relation::parse(outcome.relation()).ok(),
        resolution: Some(resolution),
    });
    issues.push(total_issue(&resource.key, resource.unit));
}

pub(super) fn build_relationship_coverage(
    resources: &[CapacityResource],
    index: &EdgeIndex<'_, '_, '_>,
) -> Result<Vec<CapacityRelationshipCoverage>, CapacityInventoryError> {
    let mut coverage = Vec::new();
    reserve(&mut coverage, resources.len())?;
    for resource in resources {
        let endpoint = super::endpoint(&resource.key)?;
        let state = match index.neighborhood(endpoint).scope_state() {
            ScopeState::Complete => RelationshipCoverageState::Complete,
            ScopeState::Incomplete => RelationshipCoverageState::Partial,
            ScopeState::Missing => RelationshipCoverageState::Missing,
        };
        coverage.push(CapacityRelationshipCoverage {
            resource: resource.key.clone(),
            state,
        });
    }
    Ok(coverage)
}

fn membership_order(left: &Membership, right: &Membership) -> Ordering {
    (
        &left.resource.account,
        &left.resource.region,
        left.unit,
        &left.relation,
        &left.related,
        left.direction,
        &left.resource,
        left.provenance.as_str(),
    )
        .cmp(&(
            &right.resource.account,
            &right.resource.region,
            right.unit,
            &right.relation,
            &right.related,
            right.direction,
            &right.resource,
            right.provenance.as_str(),
        ))
}

pub(super) fn build_relationship_totals(
    memberships: &[Membership],
    resources: &[CapacityResource],
    coverage: &[super::CapacityScopeCoverage],
    issues: &[TotalIssue],
) -> Result<Vec<CapacityRelationshipTotal>, CapacityInventoryError> {
    let mut result = Vec::new();
    reserve(&mut result, memberships.len())?;
    let mut cursor = 0;
    while cursor < memberships.len() {
        let first = memberships
            .get(cursor)
            .ok_or(CapacityInventoryError::InputLimitExceeded)?;
        let start = cursor;
        cursor = cursor
            .checked_add(1)
            .ok_or(CapacityInventoryError::InputLimitExceeded)?;
        while memberships
            .get(cursor)
            .is_some_and(|next| same_membership_group(first, next))
        {
            cursor = cursor
                .checked_add(1)
                .ok_or(CapacityInventoryError::InputLimitExceeded)?;
        }
        let rows = memberships
            .get(start..cursor)
            .ok_or(CapacityInventoryError::InputLimitExceeded)?;
        result.push(build_relationship_group(
            first, rows, resources, coverage, issues,
        )?);
    }
    Ok(result)
}

fn same_membership_group(left: &Membership, right: &Membership) -> bool {
    left.resource.account == right.resource.account
        && left.resource.region == right.resource.region
        && left.unit == right.unit
        && left.relation == right.relation
        && left.related == right.related
        && left.direction == right.direction
}

fn build_relationship_group(
    first: &Membership,
    rows: &[Membership],
    resources: &[CapacityResource],
    coverage: &[super::CapacityScopeCoverage],
    issues: &[TotalIssue],
) -> Result<CapacityRelationshipTotal, CapacityInventoryError> {
    let mut members = Vec::new();
    let mut provenance = Vec::new();
    reserve(&mut members, rows.len())?;
    reserve(&mut provenance, rows.len())?;
    let mut sums = [0_u64; 2];
    let mut known = [0_usize; 2];
    let mut overflow = [false; 2];
    for row in rows {
        if !provenance.contains(&row.provenance) {
            provenance.push(row.provenance);
        }
        if members.last() == Some(&row.resource) {
            continue;
        }
        members.push(row.resource.clone());
        let resource = resources
            .binary_search_by(|candidate| candidate.key.cmp(&row.resource))
            .ok()
            .and_then(|position| resources.get(position));
        let Some(resource) = resource else { continue };
        let measures = CapacityMeasure::for_unit(first.unit);
        for (((sum, known_resources), overflowed), measure) in sums
            .iter_mut()
            .zip(known.iter_mut())
            .zip(overflow.iter_mut())
            .zip(measures)
        {
            if let Some(value) = resource.measure(measure) {
                match sum.checked_add(value) {
                    Some(value) => *sum = value,
                    None => *overflowed = true,
                }
                *known_resources = known_resources
                    .checked_add(1)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
            }
        }
    }
    let coverage_state = coverage_state_for(
        coverage,
        &first.resource.account,
        &first.resource.region,
        first.unit,
    );
    let issue = issues
        .binary_search(&total_issue(&first.resource, first.unit))
        .is_ok();
    let partial = issue || coverage_state != CapacityCoverageState::Complete;
    let measures = relationship_measures(first.unit, sums, known, overflow, partial);
    let state = if overflow.into_iter().any(|value| value) {
        CapacityTotalState::Overflow
    } else if partial {
        CapacityTotalState::Partial
    } else {
        CapacityTotalState::Complete
    };
    Ok(CapacityRelationshipTotal {
        account: first.resource.account.clone(),
        region: first.resource.region.clone(),
        unit: first.unit,
        relationship: first.relation.clone(),
        related: first.related.clone(),
        direction: first.direction,
        provenance,
        members,
        measures,
        state,
    })
}

fn relationship_measures(
    unit: CapacityUnit,
    sums: [u64; 2],
    known: [usize; 2],
    overflow: [bool; 2],
    partial: bool,
) -> [RelationshipMeasureTotal; 2] {
    let [first_measure, second_measure] = CapacityMeasure::for_unit(unit);
    let [first_sum, second_sum] = sums;
    let [first_known, second_known] = known;
    let [first_overflow, second_overflow] = overflow;
    [
        relationship_measure(
            first_measure,
            first_sum,
            first_known,
            first_overflow,
            partial,
        ),
        relationship_measure(
            second_measure,
            second_sum,
            second_known,
            second_overflow,
            partial,
        ),
    ]
}

fn relationship_measure(
    measure: CapacityMeasure,
    sum: u64,
    known: usize,
    overflow: bool,
    partial: bool,
) -> RelationshipMeasureTotal {
    let state = if overflow {
        CapacityTotalState::Overflow
    } else if partial {
        CapacityTotalState::Partial
    } else {
        CapacityTotalState::Complete
    };
    RelationshipMeasureTotal {
        measure,
        observed: if overflow || (partial && known == 0) {
            None
        } else {
            Some(sum)
        },
        known_resources: known,
        state,
    }
}

fn resolution_order(status: Option<ResolutionStatus>) -> Option<u8> {
    status.map(|status| match status {
        ResolutionStatus::Unresolved => 0,
        ResolutionStatus::UnverifiedClaim => 1,
        ResolutionStatus::VerifiedResolved => 2,
        ResolutionStatus::VerifiedAmbiguous => 3,
    })
}

pub(super) fn unresolved_order(left: &UnresolvedCapacity, right: &UnresolvedCapacity) -> Ordering {
    (
        &left.resource,
        left.unit,
        left.reason,
        &left.relation,
        resolution_order(left.resolution),
    )
        .cmp(&(
            &right.resource,
            right.unit,
            right.reason,
            &right.relation,
            resolution_order(right.resolution),
        ))
}

pub(super) fn relationship_order(
    left: &CapacityRelationshipTotal,
    right: &CapacityRelationshipTotal,
) -> Ordering {
    (
        &left.account,
        &left.region,
        left.unit,
        &left.relationship,
        &left.related,
        left.direction,
    )
        .cmp(&(
            &right.account,
            &right.region,
            right.unit,
            &right.relationship,
            &right.related,
            right.direction,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{Kind, ResourceId};

    fn key(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
        Ok(ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::EC2::Instance")?,
            id: ResourceId::parse(id)?,
        })
    }

    fn membership(
        resource: &ResourceKey,
        related: &ResourceKey,
        provenance: EdgeSource,
    ) -> Result<Membership, Box<dyn std::error::Error>> {
        Ok(Membership {
            resource: resource.clone(),
            related: related.clone(),
            unit: CapacityUnit::Instances,
            relation: Relation::parse("links")?,
            direction: CapacityDirection::Outgoing,
            provenance,
        })
    }

    #[test]
    fn group_provenance_is_unique_across_interleaved_members()
    -> Result<(), Box<dyn std::error::Error>> {
        let a = key("i-a")?;
        let b = key("i-b")?;
        let related = key("i-related")?;
        let rows = [
            membership(&a, &related, EdgeSource::Model)?,
            membership(&a, &related, EdgeSource::ReviewedRule)?,
            membership(&b, &related, EdgeSource::Model)?,
        ];
        let first = rows.first().ok_or("missing first row")?;
        let total = build_relationship_group(first, &rows, &[], &[], &[])?;
        if total.provenance() != [EdgeSource::Model, EdgeSource::ReviewedRule] {
            return Err(format!("provenance was {:?}", total.provenance()).into());
        }
        if total.members != [a, b] {
            return Err(format!("members were {:?}", total.members).into());
        }
        Ok(())
    }
}
