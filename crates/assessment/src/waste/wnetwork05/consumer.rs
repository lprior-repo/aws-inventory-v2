//! Stateless consuming boundary for the Network policy slice.
//!
//! Conflict detection is completed before the first item for a native resource
//! identity is emitted. Thus contradictory evidence cannot leave a priced item
//! in the returned publication.
use std::cmp::Ordering;

#[cfg_attr(inventory_verus, path = "consumer/consumer_sort.rs")]
#[cfg_attr(not(inventory_verus), path = "consumer/consumer_sort.rs")]
mod consumer_sort;
use consumer_sort::sort_assessments;

#[cfg(inventory_verus)]
use super::assess_spec;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

use super::{Assessment, NetworkObservation, NoMatchReason, PolicyId, UnknownReason, assess};
#[cfg(not(any(inventory_verus, flux)))]
use super::{EvidenceError, NetworkEvidenceFields};
#[cfg(not(any(inventory_verus, flux)))]
use crate::snapshot::snap::SnapshotManifest;
#[cfg(not(any(inventory_verus, flux)))]
use inventory_read::StoredResource;

/// A complete, deduplicated report for one Network observation batch.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkReport<'a> {
    items: Vec<Assessment<'a>>,
    priced_total_micro_usd: u128,
}

#[cfg(not(inventory_verus))]
impl<'a> NetworkReport<'a> {
    /// All outcomes, preserving unknown and explicitly unpriced evidence.
    pub fn items(&self) -> &[Assessment<'a>] {
        &self.items
    }

    /// Total of priced components only.
    pub const fn priced_total_micro_usd(&self) -> u128 {
        self.priced_total_micro_usd
    }

    /// The only outcomes eligible for priced publication.
    pub fn priced_items(&self) -> impl Iterator<Item = &Assessment<'a>> {
        self.items.iter().filter(|item| item.is_priced())
    }
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(any(inventory_verus, flux)), derive(thiserror::Error))]
pub enum NetworkReportError {
    #[cfg_attr(
        not(any(inventory_verus, flux)),
        error("priced Network components exceed the report total range")
    )]
    SavingsOverflow,
}

/// Build one report after whole-batch conflict resolution and deduplication.
/// Missing prices remain explicit outcomes and never contribute savings.
#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_report<'a>(
    observations: &[NetworkObservation<'a>],
) -> Result<NetworkReport<'a>, NetworkReportError> {
    let items = consume(observations);
    let priced_total_micro_usd = items.iter().try_fold(0_u128, |total, item| match item {
        Assessment::Match {
            decision: super::CostDecision::Priced { amount_micro_usd },
            ..
        } => total
            .checked_add(u128::from(*amount_micro_usd))
            .ok_or(NetworkReportError::SavingsOverflow),
        _ => Ok(total),
    })?;
    Ok(NetworkReport {
        items,
        priced_total_micro_usd,
    })
}

/// One native stored-resource input to the production inventory report boundary.
#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy)]
pub struct NetworkInventoryInput<'resource, 'snapshot, 'manifest, 'frames> {
    pub id: PolicyId,
    pub resource: &'resource StoredResource,
    pub snapshot: &'snapshot SnapshotManifest<'manifest, 'frames>,
    pub fields: NetworkEvidenceFields,
    pub options: super::NetworkAssessmentOptions<'resource>,
}

/// Convert deployed inventory inputs and publish one conflict-resolved report.
/// Invalid native evidence aborts construction; missing policy evidence remains an
/// explicit unknown assessment and does not suppress valid siblings.
#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_inventory_report<'resource, 'snapshot, 'manifest, 'frames>(
    inputs: &[NetworkInventoryInput<'resource, 'snapshot, 'manifest, 'frames>],
) -> Result<NetworkReport<'resource>, NetworkInventoryReportError> {
    let mut observations = Vec::new();
    observations
        .try_reserve_exact(inputs.len())
        .map_err(|_| NetworkInventoryReportError::Allocation)?;
    for input in inputs {
        observations.push(NetworkObservation::from_inventory(
            input.id,
            input.resource,
            input.snapshot,
            input.fields,
            input.options,
        )?);
    }
    Ok(assess_report(&observations)?)
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Debug)]
#[cfg_attr(not(any(inventory_verus, flux)), derive(thiserror::Error))]
pub enum NetworkInventoryReportError {
    #[cfg_attr(
        not(any(inventory_verus, flux)),
        error("could not allocate native Network report observations")
    )]
    Allocation,
    #[cfg_attr(not(any(inventory_verus, flux)), error(transparent))]
    Evidence(#[cfg_attr(not(any(inventory_verus, flux)), from)] EvidenceError),
    #[cfg_attr(not(any(inventory_verus, flux)), error(transparent))]
    Report(#[cfg_attr(not(any(inventory_verus, flux)), from)] NetworkReportError),
}

#[cfg(inventory_verus)]
verus! {

pub(crate) open spec fn missing_subject_spec<'a>(observation: NetworkObservation<'a>) -> bool {
    match observation.subject {
        None => true,
        Some(subject) => subject@.len() == 0,
    }
}

pub(crate) open spec fn same_key_spec<'a>(
    left: NetworkObservation<'a>,
    right: NetworkObservation<'a>,
) -> bool {
    left.id == right.id && !missing_subject_spec(left) && !missing_subject_spec(right) && match (
        left.resource_identity,
        right.resource_identity,
    ) {
        (Some(left_identity), Some(right_identity)) => left_identity == right_identity,
        (None, None) => left.subject == right.subject,
        _ => false,
    }
}

pub(crate) open spec fn any_missing_before_spec<'a>(
    observations: Seq<NetworkObservation<'a>>,
    id: PolicyId,
    end: int,
) -> bool
    recommends
        0 <= end <= observations.len(),
    decreases end,
{
    if end <= 0 {
        false
    } else {
        any_missing_before_spec(observations, id, end - 1) || (observations[end - 1].id == id
            && missing_subject_spec(observations[end - 1]))
    }
}

pub(crate) open spec fn any_scoped_spec<'a>(
    observations: Seq<NetworkObservation<'a>>,
    id: PolicyId,
    end: int,
) -> bool
    recommends
        0 <= end <= observations.len(),
    decreases end,
{
    if end <= 0 {
        false
    } else {
        any_scoped_spec(observations, id, end - 1) || (observations[end - 1].id == id
            && !missing_subject_spec(observations[end - 1]))
    }
}

pub(crate) open spec fn prior_key_spec<'a>(
    observations: Seq<NetworkObservation<'a>>,
    current: NetworkObservation<'a>,
    end: int,
) -> bool
    recommends
        0 <= end <= observations.len(),
    decreases end,
{
    if end <= 0 {
        false
    } else {
        prior_key_spec(observations, current, end - 1) || same_key_spec(
            observations[end - 1],
            current,
        )
    }
}

pub(crate) open spec fn conflict_spec<'a>(
    observations: Seq<NetworkObservation<'a>>,
    current: NetworkObservation<'a>,
    end: int,
) -> bool
    recommends
        0 <= end <= observations.len(),
    decreases end,
{
    if end <= 0 {
        false
    } else {
        conflict_spec(observations, current, end - 1) || (same_key_spec(
            current,
            observations[end - 1],
        ) && observations[end - 1] != current)
    }
}

    pub(crate) open spec fn conflict_state_spec<'a>(
    observations: Seq<NetworkObservation<'a>>,
    current: NetworkObservation<'a>,
    end: int,
) -> (bool, bool)
    recommends
        0 <= end <= observations.len(),
    decreases end,
{
    if end <= 0 {
        (false, false)
    } else {
        let prior = conflict_state_spec(observations, current, end - 1);
        if same_key_spec(current, observations[end - 1]) {
            match assess_spec(observations[end - 1]) {
                Assessment::Unknown { .. } => (prior.0, true),
                Assessment::NoMatch { reason: NoMatchReason::ActiveCounterexample, .. } => (
                    true,
                    prior.1,
                ),
                _ => prior,
            }
        } else {
            prior
        }
    }
}

pub(crate) open spec fn conflicting_assessment_spec<'a>(
    observations: Seq<NetworkObservation<'a>>,
    current: NetworkObservation<'a>,
) -> Assessment<'a> {
    let state = conflict_state_spec(observations, current, observations.len() as int);
    if state.0 && !state.1 {
        Assessment::NoMatch { id: current.id, reason: NoMatchReason::ActiveCounterexample }
    } else {
        Assessment::Unknown { id: current.id, reason: UnknownReason::ConflictingEvidence }
    }
}

    pub(crate) open spec fn publish_spec<'a>(observations: Seq<NetworkObservation<'a>>, end: int) -> Seq<
    Assessment<'a>,
>
    recommends
        0 <= end <= observations.len(),
    decreases end,
{
    if end <= 0 {
        Seq::empty()
    } else {
        let prior = publish_spec(observations, end - 1);
        let current = observations[end - 1];
        if missing_subject_spec(current) {
            if any_missing_before_spec(observations, current.id, end - 1) {
                prior
            } else if any_scoped_spec(observations, current.id, observations.len() as int) {
                prior.push(
                    Assessment::Unknown {
                        id: current.id,
                        reason: UnknownReason::ConflictingEvidence,
                    },
                )
            } else {
                prior.push(assess_spec(current))
            }
        } else {
            if any_missing_before_spec(observations, current.id, observations.len() as int) {
                prior
            } else if prior_key_spec(observations, current, end - 1) {
                prior
            } else if conflict_spec(observations, current, observations.len() as int) {
                prior.push(conflicting_assessment_spec(observations, current))
            } else {
                prior.push(assess_spec(current))
            }
        }
    }
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == missing_subject_spec(*observation),))]
fn missing_subject(observation: &NetworkObservation<'_>) -> bool {
    match observation.subject {
        None => true,
        Some(subject) => subject.is_empty(),
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == same_key_spec(*left, *right),))]
fn same_key(left: &NetworkObservation<'_>, right: &NetworkObservation<'_>) -> bool {
    let result = left.id == right.id
        && !missing_subject(left)
        && !missing_subject(right)
        && match (left.resource_identity, right.resource_identity) {
            (Some(left_identity), Some(right_identity)) => left_identity == right_identity,
            (None, None) => left.subject == right.subject,
            _ => false,
        };
    #[cfg(inventory_verus)]
    proof! {
        reveal(same_key_spec);
        reveal(missing_subject_spec);
        assert(result == same_key_spec(*left, *right));
    }
    result
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires end <= observations@.len(),
    ensures result == any_missing_before_spec(observations@, id, end as int),
))]
fn any_missing_before<'a>(
    observations: &[NetworkObservation<'a>],
    id: PolicyId,
    end: usize,
) -> bool {
    let mut found = false;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= end && end <= observations@.len(),
            found == any_missing_before_spec(observations@, id, index as int),
        decreases end - index,
    ))]
    while index < end {
        #[cfg(inventory_verus)]
        proof! { assert(index < observations@.len()); }
        let Some(&current) = observations.get(index) else {
            break;
        };
        let Some(next_index) = index.checked_add(1) else {
            break;
        };
        if current.id == id && missing_subject(&current) {
            found = true;
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(missing_subject_spec);
            reveal(any_missing_before_spec);
            assert(found == any_missing_before_spec(
                observations@, id, next_index as int,
            ));
        }
        index = next_index;
    }
    found
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires end <= observations@.len(),
    ensures result == any_scoped_spec(observations@, id, end as int),
))]
fn any_scoped<'a>(observations: &[NetworkObservation<'a>], id: PolicyId, end: usize) -> bool {
    let mut found = false;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= end && end <= observations@.len(),
            found == any_scoped_spec(observations@, id, index as int),
        decreases end - index,
    ))]
    while index < end {
        #[cfg(inventory_verus)]
        proof! { assert(index < observations@.len()); }
        let Some(&current) = observations.get(index) else {
            break;
        };
        let Some(next_index) = index.checked_add(1) else {
            break;
        };
        if current.id == id && !missing_subject(&current) {
            found = true;
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(missing_subject_spec);
            reveal(any_scoped_spec);
            assert(found == any_scoped_spec(
                observations@, id, next_index as int,
            ));
        }
        index = next_index;
    }
    found
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires end <= observations@.len(),
    ensures result == prior_key_spec(observations@, current, end as int),
))]
fn prior_key<'a>(
    observations: &[NetworkObservation<'a>],
    current: NetworkObservation<'a>,
    end: usize,
) -> bool {
    let mut found = false;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= end && end <= observations@.len(),
            found == prior_key_spec(observations@, current, index as int),
        decreases end - index,
    ))]
    while index < end {
        #[cfg(inventory_verus)]
        proof! { assert(index < observations@.len()); }
        let Some(&other) = observations.get(index) else {
            break;
        };
        let Some(next_index) = index.checked_add(1) else {
            break;
        };
        if same_key(&other, &current) {
            found = true;
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(prior_key_spec);
            reveal(same_key_spec);
            assert(found == prior_key_spec(
                observations@, current, next_index as int,
            ));
        }
        index = next_index;
    }
    found
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires end <= observations@.len(),
    ensures result == conflict_spec(observations@, current, end as int),
))]
fn has_conflict<'a>(
    observations: &[NetworkObservation<'a>],
    current: NetworkObservation<'a>,
    end: usize,
) -> bool {
    let mut found = false;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= end && end <= observations@.len(),
            found == conflict_spec(observations@, current, index as int),
        decreases end - index,
    ))]
    while index < end {
        #[cfg(inventory_verus)]
        proof! { assert(index < observations@.len()); }
        let Some(&other) = observations.get(index) else {
            break;
        };
        let Some(next_index) = index.checked_add(1) else {
            break;
        };
        if same_key(&current, &other) && other != current {
            found = true;
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(conflict_spec);
            reveal(same_key_spec);
            assert(found == conflict_spec(
                observations@, current, next_index as int,
            ));
        }
        index = next_index;
    }
    found
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == conflict_state_spec(observations@, current, observations@.len() as int),
))]
fn conflict_state<'a>(
    observations: &[NetworkObservation<'a>],
    current: NetworkObservation<'a>,
) -> (bool, bool) {
    let mut state = (false, false);
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= observations@.len(),
            state == conflict_state_spec(observations@, current, index as int),
        decreases observations@.len() - index,
    ))]
    while index < observations.len() {
        #[cfg(inventory_verus)]
        proof! { assert(index < observations@.len()); }
        let Some(&other) = observations.get(index) else {
            break;
        };
        let Some(next_index) = index.checked_add(1) else {
            break;
        };
        if same_key(&current, &other) {
            match assess(other) {
                Assessment::Unknown { .. } => state.1 = true,
                Assessment::NoMatch {
                    reason: NoMatchReason::ActiveCounterexample,
                    ..
                } => state.0 = true,
                _ => {}
            }
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(conflict_state_spec);
            reveal(same_key_spec);
            assert(state == conflict_state_spec(
                observations@, current, next_index as int,
            ));
        }
        index = next_index;
    }
    state
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == conflicting_assessment_spec(observations@, current),
))]
fn conflicting_assessment<'a>(
    observations: &[NetworkObservation<'a>],
    current: NetworkObservation<'a>,
) -> Assessment<'a> {
    let (active, unknown) = conflict_state(observations, current);
    let result = if active && !unknown {
        Assessment::NoMatch {
            id: current.id,
            reason: NoMatchReason::ActiveCounterexample,
        }
    } else {
        Assessment::Unknown {
            id: current.id,
            reason: UnknownReason::ConflictingEvidence,
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(conflicting_assessment_spec);
        reveal(conflict_state_spec);
        assert((active, unknown) == conflict_state_spec(
            observations@, current, observations@.len() as int,
        ));
        assert(result == conflicting_assessment_spec(observations@, current));
    }
    result
}
#[cfg(inventory_verus)]
verus! {

pub open spec fn policy_rank_spec(id: PolicyId) -> u8 {
    match id {
        PolicyId::UnassociatedIpamAllocationCost => 0,
        PolicyId::OrphanedInterfaceEndpoint => 1,
    }
}

pub open spec fn variant_rank_spec(item: Assessment<'_>) -> u8 {
    match item {
        Assessment::Match { .. } => 0,
        Assessment::Unknown { .. } => 1,
        Assessment::NoMatch { .. } => 2,
    }
}

pub open spec fn compare_u8_spec(left: u8, right: u8) -> Ordering {
    if left < right {
        Ordering::Less
    } else if left > right {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

pub open spec fn unknown_reason_rank_spec(reason: UnknownReason) -> u8 {
    match reason {
        UnknownReason::MissingSubject => 0,
        UnknownReason::MissingKind => 1,
        UnknownReason::MissingSource => 2,
        UnknownReason::MissingInterval => 3,
        UnknownReason::InvalidInterval => 4,
        UnknownReason::ObservationOutsideLookback => 5,
        UnknownReason::IncompleteDependencyScope => 6,
        UnknownReason::MissingEndpointScope => 7,
        UnknownReason::EndpointScopeIdentityMismatch => 8,
        UnknownReason::EndpointScopeIntervalMismatch => 9,
        UnknownReason::EndpointScopeTooShort => 10,
        UnknownReason::InvalidEndpointScopeEvidence => 11,
        UnknownReason::MissingRouteEvidence => 12,
        UnknownReason::PartialRouteEvidence => 13,
        UnknownReason::MissingDnsEvidence => 14,
        UnknownReason::PartialDnsEvidence => 15,
        UnknownReason::MissingServiceConsumerEvidence => 16,
        UnknownReason::PartialServiceConsumerEvidence => 17,
        UnknownReason::MissingSignal => 18,
        UnknownReason::MissingSignalField => 19,
        UnknownReason::MissingQuantity => 20,
        UnknownReason::QuantitySubjectMismatch => 21,
        UnknownReason::QuantityProvenanceMismatch => 22,
        UnknownReason::InvalidPrice => 23,
        UnknownReason::MissingEniHourlyPrice => 24,
        UnknownReason::MissingDataProcessingPrice => 25,
        UnknownReason::MissingDataBytes => 26,
        UnknownReason::MissingScopeEvidenceReference => 27,
        UnknownReason::AmountOverflow => 28,
        UnknownReason::ConflictingEvidence => 29,
    }
}

pub open spec fn no_match_reason_rank_spec(reason: NoMatchReason) -> u8 {
    match reason {
        NoMatchReason::WrongKind => 0,
        NoMatchReason::WrongSource => 1,
        NoMatchReason::WrongSignal => 2,
        NoMatchReason::ActiveCounterexample => 3,
        NoMatchReason::EndpointNotInterface => 4,
        NoMatchReason::EndpointNotAvailable => 5,
        NoMatchReason::EndpointConsumerPresent => 6,
        NoMatchReason::BelowQuantityThreshold => 7,
        NoMatchReason::BelowSavingsThreshold => 8,
    }
}

pub open spec fn compare_reasons_spec(left: Assessment<'_>, right: Assessment<'_>) -> Ordering {
    let left_rank = match left {
        Assessment::Unknown { reason, .. } => unknown_reason_rank_spec(reason),
        Assessment::NoMatch { reason, .. } => no_match_reason_rank_spec(reason),
        Assessment::Match { .. } => 0,
    };
    let right_rank = match right {
        Assessment::Unknown { reason, .. } => unknown_reason_rank_spec(reason),
        Assessment::NoMatch { reason, .. } => no_match_reason_rank_spec(reason),
        Assessment::Match { .. } => 0,
    };
    compare_u8_spec(left_rank, right_rank)
}

pub open spec fn compare_optional_str_spec(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(left), Some(right)) => compare_seq_spec(left.spec_bytes(), right.spec_bytes()),
    }
}

pub open spec fn compare_seq_prefix_spec(left: Seq<u8>, right: Seq<u8>, end: int) -> Ordering
    recommends
        0 <= end <= left.len() && end <= right.len(),
    decreases end,
{
    if end <= 0 {
        Ordering::Equal
    } else {
        let prior = compare_seq_prefix_spec(left, right, end - 1);
        if prior != Ordering::Equal {
            prior
        } else if end - 1 < left.len() && end - 1 < right.len() {
            let left_byte = left[end - 1];
            let right_byte = right[end - 1];
            if left_byte < right_byte {
                Ordering::Less
            } else if left_byte > right_byte {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        } else if end - 1 < left.len() {
            Ordering::Greater
        } else if end - 1 < right.len() {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    }
}

pub open spec fn compare_seq_spec(left: Seq<u8>, right: Seq<u8>) -> Ordering {
    let common = if left.len() < right.len() {
        left.len()
    } else {
        right.len()
    };
    let prefix = compare_seq_prefix_spec(left, right, common as int);
    if prefix != Ordering::Equal {
        prefix
    } else if left.len() < right.len() {
        Ordering::Less
    } else if right.len() < left.len() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

pub(crate) open spec fn identity_key_spec<'a>(observation: NetworkObservation<'a>) -> Option<
    (&'a str, &'a str, &'a str),
> {
    match observation.resource_identity {
        Some(identity) => Some(identity),
        None => match observation.subject {
            Some(subject) => Some(("", "", subject)),
            None => None,
        },
    }
}

pub open spec fn assessment_id_spec(item: Assessment<'_>) -> PolicyId {
    match item {
        Assessment::Match { id, .. }
        | Assessment::Unknown { id, .. }
        | Assessment::NoMatch { id, .. } => id,
    }
}

    pub(crate) open spec fn publish_subjects_spec<'a>(
    observations: Seq<NetworkObservation<'a>>,
    end: int,
) -> Seq<Option<(&'a str, &'a str, &'a str)>>
    recommends
        0 <= end <= observations.len(),
    decreases end,
{
    if end <= 0 {
        Seq::empty()
    } else {
        let prior = publish_subjects_spec(observations, end - 1);
        let current = observations[end - 1];
        if missing_subject_spec(current) {
            if any_missing_before_spec(observations, current.id, end - 1) {
                prior
            } else if any_scoped_spec(observations, current.id, observations.len() as int) {
                prior.push(identity_key_spec(current))
            } else {
                prior.push(identity_key_spec(current))
            }
        } else {
            if any_missing_before_spec(observations, current.id, observations.len() as int) {
                prior
            } else if prior_key_spec(observations, current, end - 1) {
                prior
            } else if conflict_spec(observations, current, observations.len() as int) {
                prior.push(identity_key_spec(current))
            } else {
                prior.push(identity_key_spec(current))
            }
        }
    }
}

pub(crate) open spec fn compare_identity_spec<'a>(
    left: Option<(&'a str, &'a str, &'a str)>,
    right: Option<(&'a str, &'a str, &'a str)>,
) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (
            Some((left_account, left_region, left_id)),
            Some((right_account, right_region, right_id)),
        ) => {
            let account = compare_optional_str_spec(Some(left_account), Some(right_account));
            if account != Ordering::Equal {
                account
            } else {
                let region = compare_optional_str_spec(Some(left_region), Some(right_region));
                if region != Ordering::Equal {
                    region
                } else {
                    compare_optional_str_spec(Some(left_id), Some(right_id))
                }
            }
        },
    }
}

pub(crate) open spec fn compare_assessments_spec<'a>(
    left: Assessment<'a>,
    left_subject: Option<(&'a str, &'a str, &'a str)>,
    right: Assessment<'a>,
    right_subject: Option<(&'a str, &'a str, &'a str)>,
) -> Ordering {
    let policy = compare_u8_spec(
        policy_rank_spec(assessment_id_spec(left)),
        policy_rank_spec(assessment_id_spec(right)),
    );
    if policy != Ordering::Equal {
        policy
    } else {
        let subject = compare_identity_spec(left_subject, right_subject);
        if subject != Ordering::Equal {
            subject
        } else {
            let variant = compare_u8_spec(variant_rank_spec(left), variant_rank_spec(right));
            if variant != Ordering::Equal {
                variant
            } else {
                compare_reasons_spec(left, right)
            }
        }
    }
}

pub(crate) open spec fn swapped<'a>(
    items: Seq<Assessment<'a>>,
    subjects: Seq<Option<(&'a str, &'a str, &'a str)>>,
    left: int,
    right: int,
) -> (Seq<Assessment<'a>>, Seq<Option<(&'a str, &'a str, &'a str)>>) {
    (
        items.update(left, items[right]).update(right, items[left]),
        subjects.update(left, subjects[right]).update(right, subjects[left]),
    )
}

    pub(crate) open spec fn insert_to_spec<'a>(
    initial: Seq<Assessment<'a>>,
    subjects: Seq<Option<(&'a str, &'a str, &'a str)>>,
    item_index: int,
    current: int,
) -> (Seq<Assessment<'a>>, Seq<Option<(&'a str, &'a str, &'a str)>>)
    recommends
        0 <= current && current <= item_index && item_index < initial.len(),
    decreases item_index - current,
{
    if current == item_index {
        (initial, subjects)
    } else {
        let next = insert_to_spec(initial, subjects, item_index, current + 1);
        if compare_assessments_spec(
            next.0[current],
            next.1[current],
            next.0[current + 1],
            next.1[current + 1],
        ) == Ordering::Greater {
            swapped(next.0, next.1, current, current + 1)
        } else {
            next
        }
    }
}

    pub(crate) closed spec fn insertion_sort_spec<'a>(
    items: Seq<Assessment<'a>>,
    subjects: Seq<Option<(&'a str, &'a str, &'a str)>>,
    end: int,
) -> (Seq<Assessment<'a>>, Seq<Option<(&'a str, &'a str, &'a str)>>)
    recommends
        0 <= end <= items.len(),
    decreases end,
{
    if end <= 1 {
        (items, subjects)
    } else {
        let sorted = insertion_sort_spec(items, subjects, end - 1);
        insert_to_spec(sorted.0, sorted.1, end - 1, 0)
    }
}

    pub closed spec fn consume_spec<'a>(observations: Seq<NetworkObservation<'a>>) -> Seq<Assessment<'a>> {
    let published = publish_spec(observations, observations.len() as int);
    let subjects = publish_subjects_spec(observations, observations.len() as int);
    insertion_sort_spec(published, subjects, published.len() as int).0
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_rank_spec(id),))]
fn policy_rank(id: PolicyId) -> u8 {
    match id {
        PolicyId::UnassociatedIpamAllocationCost => 0,
        PolicyId::OrphanedInterfaceEndpoint => 1,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == variant_rank_spec(*item),))]
fn variant_rank(item: &Assessment<'_>) -> u8 {
    match item {
        Assessment::Match { .. } => 0,
        Assessment::Unknown { .. } => 1,
        Assessment::NoMatch { .. } => 2,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == compare_u8_spec(left, right),))]
fn compare_u8(left: u8, right: u8) -> Ordering {
    if left < right {
        Ordering::Less
    } else if left > right {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == unknown_reason_rank_spec(*reason),))]
fn unknown_reason_rank(reason: &UnknownReason) -> u8 {
    match reason {
        UnknownReason::MissingSubject => 0,
        UnknownReason::MissingKind => 1,
        UnknownReason::MissingSource => 2,
        UnknownReason::MissingInterval => 3,
        UnknownReason::InvalidInterval => 4,
        UnknownReason::ObservationOutsideLookback => 5,
        UnknownReason::IncompleteDependencyScope => 6,
        UnknownReason::MissingEndpointScope => 7,
        UnknownReason::EndpointScopeIdentityMismatch => 8,
        UnknownReason::EndpointScopeIntervalMismatch => 9,
        UnknownReason::EndpointScopeTooShort => 10,
        UnknownReason::InvalidEndpointScopeEvidence => 11,
        UnknownReason::MissingRouteEvidence => 12,
        UnknownReason::PartialRouteEvidence => 13,
        UnknownReason::MissingDnsEvidence => 14,
        UnknownReason::PartialDnsEvidence => 15,
        UnknownReason::MissingServiceConsumerEvidence => 16,
        UnknownReason::PartialServiceConsumerEvidence => 17,
        UnknownReason::MissingSignal => 18,
        UnknownReason::MissingSignalField => 19,
        UnknownReason::MissingQuantity => 20,
        UnknownReason::QuantitySubjectMismatch => 21,
        UnknownReason::QuantityProvenanceMismatch => 22,
        UnknownReason::InvalidPrice => 23,
        UnknownReason::MissingEniHourlyPrice => 24,
        UnknownReason::MissingDataProcessingPrice => 25,
        UnknownReason::MissingDataBytes => 26,
        UnknownReason::MissingScopeEvidenceReference => 27,
        UnknownReason::AmountOverflow => 28,
        UnknownReason::ConflictingEvidence => 29,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == no_match_reason_rank_spec(*reason),))]
fn no_match_reason_rank(reason: &NoMatchReason) -> u8 {
    match reason {
        NoMatchReason::WrongKind => 0,
        NoMatchReason::WrongSource => 1,
        NoMatchReason::WrongSignal => 2,
        NoMatchReason::ActiveCounterexample => 3,
        NoMatchReason::EndpointNotInterface => 4,
        NoMatchReason::EndpointNotAvailable => 5,
        NoMatchReason::EndpointConsumerPresent => 6,
        NoMatchReason::BelowQuantityThreshold => 7,
        NoMatchReason::BelowSavingsThreshold => 8,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == compare_reasons_spec(*left, *right),
))]
fn compare_reasons(left: &Assessment<'_>, right: &Assessment<'_>) -> Ordering {
    let left_rank = match left {
        Assessment::Unknown { reason, .. } => unknown_reason_rank(reason),
        Assessment::NoMatch { reason, .. } => no_match_reason_rank(reason),
        Assessment::Match { .. } => 0,
    };
    let right_rank = match right {
        Assessment::Unknown { reason, .. } => unknown_reason_rank(reason),
        Assessment::NoMatch { reason, .. } => no_match_reason_rank(reason),
        Assessment::Match { .. } => 0,
    };
    compare_u8(left_rank, right_rank)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == compare_optional_str_spec(left, right),
))]
fn compare_optional_str(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(left), Some(right)) => {
            let left_bytes = left.as_bytes();
            let right_bytes = right.as_bytes();
            #[cfg(inventory_verus)]
            proof! {
                assert(left_bytes@ == left.spec_bytes());
                assert(right_bytes@ == right.spec_bytes());
            }
            compare_bytes(left_bytes, right_bytes)
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == compare_seq_spec(left@, right@),
))]
fn compare_bytes(left: &[u8], right: &[u8]) -> Ordering {
    let mut ordering = Ordering::Equal;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= left@.len() && index <= right@.len(),
            ordering == compare_seq_prefix_spec(left@, right@, index as int),
        decreases left@.len() - index,
    ))]
    while index < left.len() && index < right.len() {
        #[cfg(inventory_verus)]
        proof! {
            assert(index < left@.len());
            assert(index < right@.len());
        }
        let Some(next_index) = index.checked_add(1) else {
            break;
        };
        let (Some(&left_byte), Some(&right_byte)) = (left.get(index), right.get(index)) else {
            break;
        };
        if ordering == Ordering::Equal {
            if left_byte < right_byte {
                ordering = Ordering::Less;
            } else if left_byte > right_byte {
                ordering = Ordering::Greater;
            }
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(compare_seq_prefix_spec);
            assert(ordering == compare_seq_prefix_spec(
                left@, right@, next_index as int,
            ));
        }
        index = next_index;
    }
    let result = if ordering != Ordering::Equal {
        ordering
    } else if index < left.len() {
        Ordering::Greater
    } else if index < right.len() {
        Ordering::Less
    } else {
        Ordering::Equal
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(compare_seq_spec);
        reveal(compare_seq_prefix_spec);
        if left@.len() < right@.len() {
            assert(index as int == left@.len());
            assert((index as int) < right@.len());
        } else if right@.len() < left@.len() {
            assert(index as int == right@.len());
            assert((index as int) < left@.len());
        } else {
            assert(index as int == left@.len());
            assert(index as int == right@.len());
        }
        assert(ordering == compare_seq_prefix_spec(left@, right@, index as int));
        assert(result == compare_seq_spec(left@, right@));
    }
    result
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == assessment_id_spec(*item),))]
fn assessment_id(item: &Assessment<'_>) -> PolicyId {
    match item {
        Assessment::Match { id, .. }
        | Assessment::Unknown { id, .. }
        | Assessment::NoMatch { id, .. } => *id,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == identity_key_spec(*observation),
))]
fn identity_key<'a>(observation: &NetworkObservation<'a>) -> Option<(&'a str, &'a str, &'a str)> {
    let result = match observation.resource_identity {
        Some(identity) => Some(identity),
        None => match observation.subject {
            Some(subject) => Some(("", "", subject)),
            None => None,
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(identity_key_spec);
        assert(result == identity_key_spec(*observation));
    }
    result
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == compare_identity_spec(left, right),
))]
fn compare_identity<'a>(
    left: Option<(&'a str, &'a str, &'a str)>,
    right: Option<(&'a str, &'a str, &'a str)>,
) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (
            Some((left_account, left_region, left_id)),
            Some((right_account, right_region, right_id)),
        ) => {
            let account = compare_optional_str(Some(left_account), Some(right_account));
            if account != Ordering::Equal {
                account
            } else {
                let region = compare_optional_str(Some(left_region), Some(right_region));
                if region != Ordering::Equal {
                    region
                } else {
                    compare_optional_str(Some(left_id), Some(right_id))
                }
            }
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == compare_assessments_spec(*left, left_subject, *right, right_subject),
))]
fn compare_assessments<'a>(
    left: &Assessment<'a>,
    left_subject: Option<(&'a str, &'a str, &'a str)>,
    right: &Assessment<'a>,
    right_subject: Option<(&'a str, &'a str, &'a str)>,
) -> Ordering {
    let policy = compare_u8(
        policy_rank(assessment_id(left)),
        policy_rank(assessment_id(right)),
    );
    if policy != Ordering::Equal {
        policy
    } else {
        let subject = compare_identity(left_subject, right_subject);
        if subject != Ordering::Equal {
            subject
        } else {
            let variant = compare_u8(variant_rank(left), variant_rank(right));
            if variant != Ordering::Equal {
                variant
            } else {
                compare_reasons(left, right)
            }
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires (a < old(rows)@.len()) && (b < old(rows)@.len()) &&
        (a < old(subjects)@.len()) && (b < old(subjects)@.len()),
    ensures (final(rows)@, final(subjects)@) == swapped(
        old(rows)@, old(subjects)@, a as int, b as int,
    ),
))]
fn swap_assessments<'a>(
    rows: &mut [Assessment<'a>],
    subjects: &mut [Option<(&'a str, &'a str, &'a str)>],
    a: usize,
    b: usize,
) {
    rows.swap(a, b);
    subjects.swap(a, b);
}
#[cfg(inventory_verus)]
verus! {

pub(crate) open spec fn non_active_assessment_spec(item: Assessment<'_>) -> bool {
    match item {
        Assessment::Match { .. } | Assessment::Unknown { .. } => true,
        _ => false,
    }
}

pub(crate) open spec fn cross_account_conditions_spec<'a>(
    first: NetworkObservation<'a>,
    second: NetworkObservation<'a>,
) -> bool {
    !missing_subject_spec(first)
        && !missing_subject_spec(second)
        && first.id == second.id
        && first.resource_identity.is_some()
        && second.resource_identity.is_some()
        && first.resource_identity != second.resource_identity
        && compare_identity_spec(first.resource_identity, second.resource_identity)
            != Ordering::Greater
}

pub(crate) open spec fn conflict_result_spec<'a>(first: NetworkObservation<'a>) -> Assessment<'a> {
    Assessment::Unknown { id: first.id, reason: UnknownReason::ConflictingEvidence }
}

pub(crate) proof fn publish_single_spec<'a>(observation: NetworkObservation<'a>)
    ensures
        publish_spec(seq![observation], 1) == seq![assess_spec(observation)],
        publish_subjects_spec(seq![observation], 1) == seq![identity_key_spec(observation)],
{
    reveal(publish_spec);
    reveal(publish_subjects_spec);
    reveal(any_missing_before_spec);
    reveal(any_scoped_spec);
    reveal(prior_key_spec);
    reveal(conflict_spec);
    reveal(same_key_spec);
    reveal(missing_subject_spec);
    if missing_subject_spec(observation) {
        assert(any_scoped_spec(seq![observation], observation.id, 1) == false);
    } else {
        assert(any_missing_before_spec(seq![observation], observation.id, 1) == false);
        assert(prior_key_spec(seq![observation], observation, 0) == false);
        assert(conflict_spec(seq![observation], observation, 1) == false);
    }
}

pub(crate) proof fn publish_cross_account_spec<'a>(
    first: NetworkObservation<'a>,
    second: NetworkObservation<'a>,
)
    requires
        cross_account_conditions_spec(first, second),
    ensures
        publish_spec(seq![first, second], 2) == seq![assess_spec(first), assess_spec(second)],
{
    reveal(publish_spec);
    reveal(publish_subjects_spec);
    reveal(any_missing_before_spec);
    reveal(prior_key_spec);
    reveal(conflict_spec);
    reveal(same_key_spec);
    reveal(missing_subject_spec);
    assert(any_missing_before_spec(seq![first, second], first.id, 2) == false);
    assert(prior_key_spec(seq![first, second], first, 0) == false);
    assert(prior_key_spec(seq![first, second], second, 1) == false);
    assert(!same_key_spec(first, second));
    assert(conflict_spec(seq![first, second], first, 2) == false);
    assert(conflict_spec(seq![first, second], second, 2) == false);
}

pub(crate) proof fn publish_duplicate_spec<'a>(observation: NetworkObservation<'a>)
    ensures
        publish_spec(seq![observation, observation], 2) == seq![assess_spec(observation)],
        publish_subjects_spec(seq![observation, observation], 2) == seq![
            identity_key_spec(observation),
        ],
{
    publish_single_spec(observation);
    reveal(publish_spec);
    reveal(publish_subjects_spec);
    reveal(any_missing_before_spec);
    reveal(prior_key_spec);
    reveal(same_key_spec);
    reveal(missing_subject_spec);
    if missing_subject_spec(observation) {
        assert(any_missing_before_spec(seq![observation, observation], observation.id, 1));
    } else {
        assert(any_missing_before_spec(seq![observation, observation], observation.id, 2) == false);
        assert(prior_key_spec(seq![observation, observation], observation, 1));
    }
}

pub(crate) proof fn consume_conflict_nonactive_spec<'a>(
    first: NetworkObservation<'a>,
    second: NetworkObservation<'a>,
)
    requires
        !missing_subject_spec(first),
        same_key_spec(first, second),
        first != second,
        non_active_assessment_spec(assess_spec(first)),
        non_active_assessment_spec(assess_spec(second)),
    ensures
        consume_spec(seq![first, second]) == seq![conflict_result_spec(first)],
{
    reveal(consume_spec);
    reveal(assess_spec);
    reveal_with_fuel(publish_spec, 3);
    reveal(publish_subjects_spec);
    reveal(insertion_sort_spec);
    reveal_with_fuel(any_missing_before_spec, 3);
    reveal_with_fuel(any_scoped_spec, 3);
    reveal_with_fuel(prior_key_spec, 3);
    reveal_with_fuel(conflict_spec, 3);
    reveal(same_key_spec);
    reveal(conflict_state_spec);
    reveal(conflicting_assessment_spec);
    reveal(non_active_assessment_spec);
    reveal(missing_subject_spec);
    reveal(cross_account_conditions_spec);
    reveal(conflict_result_spec);
    assert(!missing_subject_spec(second));
    assert(second.id == first.id);
    assert(any_missing_before_spec(seq![first, second], first.id, 2) == false);
    assert(prior_key_spec(seq![first, second], second, 1));
    assert(conflict_spec(seq![first, second], first, 2));
    match assess_spec(first) {
        Assessment::Match { .. } => {
            match assess_spec(second) {
                Assessment::Match { .. } | Assessment::Unknown { .. } => {
                    assert(conflict_state_spec(seq![first, second], first, 2).0 == false);
                },
                _ => {
                    assert(false);
                },
            }
        },
        Assessment::Unknown { .. } => {
            match assess_spec(second) {
                Assessment::Match { .. } | Assessment::Unknown { .. } => {
                    assert(conflict_state_spec(seq![first, second], first, 2).0 == false);
                },
                _ => {
                    assert(false);
                },
            }
        },
        _ => {
            assert(false);
        },
    }
    assert(conflicting_assessment_spec(seq![first, second], first) == Assessment::Unknown {
        id: first.id,
        reason: UnknownReason::ConflictingEvidence,
    });
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result@ == consume_spec(observations@),
))]
pub fn consume<'a>(observations: &[NetworkObservation<'a>]) -> Vec<Assessment<'a>> {
    let mut published: Vec<Assessment<'a>> = Vec::new();
    let mut published_subjects: Vec<Option<(&'a str, &'a str, &'a str)>> = Vec::new();
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= observations@.len(),
            published@ == publish_spec(observations@, index as int),
            published_subjects@ == publish_subjects_spec(observations@, index as int),
            published@.len() == published_subjects@.len(),
        decreases observations@.len() - index,
    ))]
    while index < observations.len() {
        #[cfg(inventory_verus)]
        proof! { assert(index < observations@.len()); }
        let Some(&current) = observations.get(index) else {
            break;
        };
        let Some(next_index) = index.checked_add(1) else {
            break;
        };
        if missing_subject(&current) {
            let prior_missing = any_missing_before(observations, current.id, index);
            if !prior_missing {
                let scoped = any_scoped(observations, current.id, observations.len());
                if scoped {
                    published.push(Assessment::Unknown {
                        id: current.id,
                        reason: UnknownReason::ConflictingEvidence,
                    });
                    published_subjects.push(identity_key(&current));
                } else {
                    published.push(assess(current));
                    published_subjects.push(identity_key(&current));
                }
            }
        } else {
            let missing = any_missing_before(observations, current.id, observations.len());
            if !missing {
                let prior = prior_key(observations, current, index);
                if !prior {
                    let conflict = has_conflict(observations, current, observations.len());
                    if conflict {
                        published.push(conflicting_assessment(observations, current));
                        published_subjects.push(identity_key(&current));
                    } else {
                        published.push(assess(current));
                        published_subjects.push(identity_key(&current));
                    }
                }
            }
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(missing_subject_spec);
            reveal(publish_spec);
            reveal(publish_subjects_spec);
            assert(published@ == publish_spec(observations@, next_index as int));
            assert(published_subjects@ == publish_subjects_spec(observations@, next_index as int));
        }
        index = next_index;
    }
    #[cfg(inventory_verus)]
    proof_decl! {
        let ghost unpublished = (published@, published_subjects@);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(publish_spec);
        reveal(publish_subjects_spec);
        assert(unpublished.0 == publish_spec(observations@, observations@.len() as int));
        assert(unpublished.1 == publish_subjects_spec(observations@, observations@.len() as int));
    }
    sort_assessments(published.as_mut_slice(), published_subjects.as_mut_slice());
    #[cfg(inventory_verus)]
    proof! {
        reveal(insertion_sort_spec);
        reveal(consume_spec);
        assert((published@, published_subjects@) == insertion_sort_spec(
            unpublished.0, unpublished.1, unpublished.0.len() as int,
        ));
        assert(published@ == consume_spec(observations@));
    }
    published
}
