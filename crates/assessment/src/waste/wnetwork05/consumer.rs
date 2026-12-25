//! Stateless consuming boundary for the Network policy slice.
//!
//! Conflict detection is completed before the first item for a native resource
//! identity is emitted. Thus contradictory evidence cannot leave a priced item
//! in the returned publication.
use std::cmp::Ordering;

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

pub(crate) enum Publication {
    Skip,
    AssessCurrent,
    ConflictingEvidence,
    ActiveCounterexample,
}

pub(crate) struct PublicationFacts {
    pub(crate) missing_subject: bool,
    pub(crate) missing_before: bool,
    pub(crate) missing_in_batch: bool,
    pub(crate) scoped: bool,
    pub(crate) duplicate_of_prior: bool,
    pub(crate) conflict: bool,
    pub(crate) conflict_active_only: bool,
}

pub(crate) fn publication(facts: PublicationFacts) -> Publication {
    if facts.missing_subject {
        if facts.missing_before {
            Publication::Skip
        } else if facts.scoped {
            Publication::ConflictingEvidence
        } else {
            Publication::AssessCurrent
        }
    } else if facts.missing_in_batch || facts.duplicate_of_prior {
        Publication::Skip
    } else if !facts.conflict {
        Publication::AssessCurrent
    } else if facts.conflict_active_only {
        Publication::ActiveCounterexample
    } else {
        Publication::ConflictingEvidence
    }
}

fn missing_subject(observation: &NetworkObservation<'_>) -> bool {
    match observation.subject {
        None => true,
        Some(subject) => subject.is_empty(),
    }
}

fn same_key(left: &NetworkObservation<'_>, right: &NetworkObservation<'_>) -> bool {
    left.id == right.id
        && !missing_subject(left)
        && !missing_subject(right)
        && match (left.resource_identity, right.resource_identity) {
            (Some(left_identity), Some(right_identity)) => left_identity == right_identity,
            (None, None) => left.subject == right.subject,
            _ => false,
        }
}

fn identity_key<'a>(observation: &NetworkObservation<'a>) -> Option<(&'a str, &'a str, &'a str)> {
    observation
        .resource_identity
        .or_else(|| observation.subject.map(|subject| ("", "", subject)))
}

fn publication_facts(
    observations: &[NetworkObservation<'_>],
    index: usize,
    current: &NetworkObservation<'_>,
) -> PublicationFacts {
    if missing_subject(current) {
        return PublicationFacts {
            missing_subject: true,
            missing_before: observations
                .iter()
                .take(index)
                .any(|other| other.id == current.id && missing_subject(other)),
            missing_in_batch: false,
            scoped: observations
                .iter()
                .any(|other| other.id == current.id && !missing_subject(other)),
            duplicate_of_prior: false,
            conflict: false,
            conflict_active_only: false,
        };
    }
    let conflict = observations
        .iter()
        .any(|other| same_key(current, other) && other != current);
    let conflict_active_only = conflict && {
        let (active, unknown) = observations
            .iter()
            .filter(|other| same_key(current, other))
            .fold((false, false), |(active, unknown), other| {
                match assess(*other) {
                    Assessment::Unknown { .. } => (active, true),
                    Assessment::NoMatch {
                        reason: NoMatchReason::ActiveCounterexample,
                        ..
                    } => (true, unknown),
                    _ => (active, unknown),
                }
            });
        active && !unknown
    };
    PublicationFacts {
        missing_subject: false,
        missing_before: false,
        missing_in_batch: observations
            .iter()
            .any(|other| other.id == current.id && missing_subject(other)),
        scoped: false,
        duplicate_of_prior: observations
            .iter()
            .take(index)
            .any(|other| same_key(other, current)),
        conflict,
        conflict_active_only,
    }
}

/// Publish one conflict-resolved, deduplicated batch in policy, identity, variant
/// and reason order. The sort is stable, so equal keys keep their batch order.
pub fn consume<'a>(observations: &[NetworkObservation<'a>]) -> Vec<Assessment<'a>> {
    let mut published: Vec<(Assessment<'a>, Option<(&'a str, &'a str, &'a str)>)> = observations
        .iter()
        .enumerate()
        .filter_map(|(index, current)| {
            let item = match publication(publication_facts(observations, index, current)) {
                Publication::Skip => return None,
                Publication::AssessCurrent => assess(*current),
                Publication::ConflictingEvidence => Assessment::Unknown {
                    id: current.id,
                    reason: UnknownReason::ConflictingEvidence,
                },
                Publication::ActiveCounterexample => Assessment::NoMatch {
                    id: current.id,
                    reason: NoMatchReason::ActiveCounterexample,
                },
            };
            Some((item, identity_key(current)))
        })
        .collect();
    published.sort_by(|(left, left_subject), (right, right_subject)| {
        compare_assessments(left, *left_subject, right, *right_subject)
    });
    published.into_iter().map(|(item, _)| item).collect()
}

fn variant_rank(item: &Assessment<'_>) -> u8 {
    match item {
        Assessment::Match { .. } => 0,
        Assessment::Unknown { .. } => 1,
        Assessment::NoMatch { .. } => 2,
    }
}

fn compare_reasons(left: &Assessment<'_>, right: &Assessment<'_>) -> Ordering {
    match (left, right) {
        (Assessment::Unknown { reason: left, .. }, Assessment::Unknown { reason: right, .. }) => {
            left.cmp(right)
        }
        (Assessment::NoMatch { reason: left, .. }, Assessment::NoMatch { reason: right, .. }) => {
            left.cmp(right)
        }
        _ => Ordering::Equal,
    }
}

fn compare_assessments<'a>(
    left: &Assessment<'a>,
    left_subject: Option<(&'a str, &'a str, &'a str)>,
    right: &Assessment<'a>,
    right_subject: Option<(&'a str, &'a str, &'a str)>,
) -> Ordering {
    left.id()
        .cmp(&right.id())
        .then_with(|| left_subject.cmp(&right_subject))
        .then_with(|| variant_rank(left).cmp(&variant_rank(right)))
        .then_with(|| compare_reasons(left, right))
}
