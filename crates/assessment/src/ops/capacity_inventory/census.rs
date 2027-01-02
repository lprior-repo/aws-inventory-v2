use std::cmp::Ordering;

use super::identity_core::{compare_node_identity, identity_from_parts};
use super::{
    ATHENA_KIND, CapacityCoverageState, CapacityInventoryError, CapacityScopeCoverage,
    CapacityUnit, CapacityUnknownReason, EC2_KIND, MAX_CAPACITY_RESOURCES, NativeAuthorityEvidence,
    Observation, SweepCompletion, SweepSnapshot, UnresolvedCapacity, reserve, service_operation,
    unresolved_resource,
};
use crate::maps::graph::node_identity;
use crate::snapshot::s05::OperationScope;

pub(super) fn bind_capacity_census<'observation>(
    census: &NativeAuthorityEvidence<'_, '_>,
    observations: impl Iterator<Item = &'observation Observation> + Clone,
    snapshot: &SweepSnapshot,
    coverage: &mut [CapacityScopeCoverage],
) -> Result<Vec<UnresolvedCapacity>, CapacityInventoryError> {
    let candidates = census_candidates(observations)?;
    let mut unresolved = Vec::new();
    reserve(&mut unresolved, candidates.len())?;
    for row in coverage.iter_mut().filter(|row| row.unit.supported()) {
        if row.state != CapacityCoverageState::Complete {
            continue;
        }
        let (service, operation) = service_operation(row.unit);
        let account = row.account.as_str();
        let region = row.region.as_str();
        let sweep_id = snapshot.identity().sweep_id().as_str();
        let operation_scope = OperationScope {
            account,
            region,
            service,
            operation,
            sweep_id,
        };
        let complete = census.operation_scope_is_complete(&operation_scope)
            && snapshot_covers_scope(snapshot, account, region, service, operation);
        let Some(members) = census.operation_census(&operation_scope) else {
            row.state = CapacityCoverageState::Partial;
            continue;
        };
        let (mut expected, members_match_scope) =
            capacity_census_members(members, account, region, &mut unresolved)?;
        expected.sort_unstable_by(|left, right| {
            compare_node_identity(node_identity(left.key()), node_identity(right.key()))
        });
        let observed = scope_candidates(&candidates, account, region)?;
        let matches = census_members_match(&expected, observed, &mut unresolved)?;
        if !complete || !members_match_scope || !matches {
            row.state = CapacityCoverageState::Partial;
        }
    }
    Ok(unresolved)
}

fn census_candidates<'a>(
    observations: impl Iterator<Item = &'a Observation> + Clone,
) -> Result<Vec<&'a Observation>, CapacityInventoryError> {
    let mut candidates = Vec::new();
    reserve(&mut candidates, observations.clone().count())?;
    for observation in observations {
        if observation.key().kind.as_str() == EC2_KIND {
            candidates.push(observation);
        }
    }
    candidates.sort_unstable_by(|left, right| {
        compare_node_identity(node_identity(left.key()), node_identity(right.key()))
    });
    candidates.dedup_by(|left, right| left.key() == right.key());
    Ok(candidates)
}

fn snapshot_covers_scope(
    snapshot: &SweepSnapshot,
    account: &str,
    region: &str,
    service: &str,
    operation: &str,
) -> bool {
    snapshot.identity().completion() == SweepCompletion::Complete
        && snapshot
            .identity()
            .accounts()
            .iter()
            .any(|value| value.as_str() == account)
        && snapshot
            .identity()
            .regions()
            .iter()
            .any(|value| value.as_str() == region)
        && snapshot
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

fn scope_candidates<'a, 'obs>(
    candidates: &'a [&'obs Observation],
    account: &str,
    region: &str,
) -> Result<&'a [&'obs Observation], CapacityInventoryError> {
    let range_start = candidates.partition_point(|observation| {
        (
            observation.key().account.as_str(),
            observation.key().region.as_str(),
        ) < (account, region)
    });
    let range_end = candidates.partition_point(|observation| {
        (
            observation.key().account.as_str(),
            observation.key().region.as_str(),
        ) <= (account, region)
    });
    candidates
        .get(range_start..range_end)
        .ok_or(CapacityInventoryError::InputLimitExceeded)
}

fn census_members_match(
    expected: &[&Observation],
    observed: &[&Observation],
    unresolved: &mut Vec<UnresolvedCapacity>,
) -> Result<bool, CapacityInventoryError> {
    let additional = expected
        .len()
        .checked_add(observed.len())
        .ok_or(CapacityInventoryError::InputLimitExceeded)?;
    unresolved.try_reserve(additional)?;
    let mut matches = true;
    for step in member_steps(expected, observed) {
        match step? {
            MemberStep::ExpectedOnly(observation) => {
                matches = false;
                record_incomplete_member(observation, unresolved);
            }
            MemberStep::ObservedOnly(observation) => {
                matches = false;
                record_incomplete_member(observation, unresolved);
            }
            MemberStep::Pair(inner_expected, inner_observed) => {
                if inner_expected.record() != inner_observed.record() {
                    matches = false;
                    record_incomplete_member(inner_expected, unresolved);
                }
            }
        }
    }
    Ok(matches)
}

enum MemberStep<'observation> {
    ExpectedOnly(&'observation Observation),
    ObservedOnly(&'observation Observation),
    Pair(&'observation Observation, &'observation Observation),
}

struct MemberSteps<'a, 'observation> {
    expected: &'a [&'observation Observation],
    observed: &'a [&'observation Observation],
    expected_index: usize,
    observed_index: usize,
}

impl<'a, 'observation> Iterator for MemberSteps<'a, 'observation> {
    type Item = Result<MemberStep<'observation>, CapacityInventoryError>;

    fn next(&mut self) -> Option<Self::Item> {
        let present_expected = self.expected.get(self.expected_index).copied();
        let present_observed = self.observed.get(self.observed_index).copied();
        let step = match (present_expected, present_observed) {
            (Some(expected_observation), Some(observed_observation)) => {
                match compare_node_identity(
                    node_identity(expected_observation.key()),
                    node_identity(observed_observation.key()),
                ) {
                    Ordering::Less => MemberStep::ExpectedOnly(expected_observation),
                    Ordering::Greater => MemberStep::ObservedOnly(observed_observation),
                    Ordering::Equal => MemberStep::Pair(expected_observation, observed_observation),
                }
            }
            (Some(expected_observation), None) => MemberStep::ExpectedOnly(expected_observation),
            (None, Some(observed_observation)) => MemberStep::ObservedOnly(observed_observation),
            (None, None) => return None,
        };
        let advance_expected = !matches!(step, MemberStep::ObservedOnly(_));
        let advance_observed = !matches!(step, MemberStep::ExpectedOnly(_));
        if advance_expected {
            let Some(next) = self.expected_index.checked_add(1) else {
                return Some(Err(CapacityInventoryError::InputLimitExceeded));
            };
            self.expected_index = next;
        }
        if advance_observed {
            let Some(next) = self.observed_index.checked_add(1) else {
                return Some(Err(CapacityInventoryError::InputLimitExceeded));
            };
            self.observed_index = next;
        }
        Some(Ok(step))
    }
}

fn member_steps<'a, 'observation>(
    expected: &'a [&'observation Observation],
    observed: &'a [&'observation Observation],
) -> MemberSteps<'a, 'observation> {
    MemberSteps {
        expected,
        observed,
        expected_index: 0,
        observed_index: 0,
    }
}

fn record_incomplete_member(observation: &Observation, unresolved: &mut Vec<UnresolvedCapacity>) {
    unresolved.push(unresolved_resource(
        observation.key(),
        Some(CapacityUnit::Instances),
        CapacityUnknownReason::IncompleteCapacityCensus,
    ));
}

fn capacity_census_members<'a>(
    members: impl Iterator<Item = &'a Observation>,
    account: &str,
    region: &str,
    unresolved: &mut Vec<UnresolvedCapacity>,
) -> Result<(Vec<&'a Observation>, bool), CapacityInventoryError> {
    let mut expected = Vec::new();
    let mut members_match_scope = true;
    for observation in members {
        let key = observation.key();
        if compare_node_identity(
            identity_from_parts(account, region, EC2_KIND, key.id.as_str()),
            node_identity(key),
        ) != Ordering::Equal
        {
            members_match_scope = false;
            if key.account.as_str() == account && key.region.as_str() == region {
                unresolved.try_reserve(1)?;
                let unit = (key.kind.as_str() == ATHENA_KIND).then_some(CapacityUnit::Dpus);
                unresolved.push(unresolved_resource(
                    key,
                    unit,
                    CapacityUnknownReason::UnsupportedCapacityKind,
                ));
            }
            continue;
        }
        if expected.len() >= MAX_CAPACITY_RESOURCES {
            return Err(CapacityInventoryError::InputLimitExceeded);
        }
        if expected.len() == expected.capacity() {
            expected.try_reserve(1)?;
        }
        expected.push(observation);
    }
    Ok((expected, members_match_scope))
}
