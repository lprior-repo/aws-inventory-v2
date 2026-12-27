use std::cmp::Ordering;

use super::identity_core::{compare_node_identity, identity_from_parts};
use super::*;
use crate::maps::graph::node_identity;

pub(super) fn bind_capacity_census<'observation>(
    census: &NativeAuthorityEvidence<'_, '_>,
    observations: impl Iterator<Item = &'observation Observation> + Clone,
    snapshot: &SweepSnapshot,
    coverage: &mut [CapacityScopeCoverage],
) -> Result<Vec<UnresolvedCapacity>, CapacityInventoryError> {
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
        let complete = census
            .operation_scope_is_complete(account, region, service, operation, sweep_id)
            && snapshot.identity().completion() == SweepCompletion::Complete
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
                .any(|value| value.as_str() == operation);
        let Some(members) = census.operation_census(account, region, service, operation, sweep_id)
        else {
            row.state = CapacityCoverageState::Partial;
            continue;
        };
        let (mut expected, members_match_scope) =
            capacity_census_members(members, account, region, &mut unresolved)?;
        expected.sort_unstable_by(|left, right| {
            compare_node_identity(node_identity(left.key()), node_identity(right.key()))
        });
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
        let observed = candidates
            .get(range_start..range_end)
            .ok_or(CapacityInventoryError::InputLimitExceeded)?;
        let matches = census_members_match(&expected, observed, &mut unresolved)?;
        if !complete || !members_match_scope || !matches {
            row.state = CapacityCoverageState::Partial;
        }
    }
    Ok(unresolved)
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
    unresolved
        .try_reserve(additional)
        .map_err(|_| CapacityInventoryError::Allocation)?;
    let (mut expected_index, mut observed_index) = (0, 0);
    let mut matches = true;
    while expected_index < expected.len() || observed_index < observed.len() {
        let ordering = match (expected.get(expected_index), observed.get(observed_index)) {
            (Some(expected), Some(observed)) => {
                compare_node_identity(node_identity(expected.key()), node_identity(observed.key()))
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => break,
        };
        match ordering {
            Ordering::Less => {
                matches = false;
                let observation = expected
                    .get(expected_index)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
                unresolved.push(unresolved_resource(
                    observation.key(),
                    Some(CapacityUnit::Instances),
                    CapacityUnknownReason::IncompleteCapacityCensus,
                ));
                expected_index = expected_index
                    .checked_add(1)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
            }
            Ordering::Greater => {
                matches = false;
                let observation = observed
                    .get(observed_index)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
                unresolved.push(unresolved_resource(
                    observation.key(),
                    Some(CapacityUnit::Instances),
                    CapacityUnknownReason::IncompleteCapacityCensus,
                ));
                observed_index = observed_index
                    .checked_add(1)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
            }
            Ordering::Equal => {
                let expected = expected
                    .get(expected_index)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
                let observed = observed
                    .get(observed_index)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
                if expected.record() != observed.record() {
                    matches = false;
                    unresolved.push(unresolved_resource(
                        expected.key(),
                        Some(CapacityUnit::Instances),
                        CapacityUnknownReason::IncompleteCapacityCensus,
                    ));
                }
                expected_index = expected_index
                    .checked_add(1)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
                observed_index = observed_index
                    .checked_add(1)
                    .ok_or(CapacityInventoryError::InputLimitExceeded)?;
            }
        }
    }
    Ok(matches && expected_index == expected.len() && observed_index == observed.len())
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
                unresolved
                    .try_reserve(1)
                    .map_err(|_| CapacityInventoryError::Allocation)?;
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
            expected
                .try_reserve(1)
                .map_err(|_| CapacityInventoryError::Allocation)?;
        }
        expected.push(observation);
    }
    Ok((expected, members_match_scope))
}
