use super::{
    HealthEventFixture, health_change, health_event_arn, resource_key, resource_key_named,
    valid_event, valid_event_fixture,
};
use inventory_core::inventory::{EpochMillis, Region, ResourceKey};
use std::cell::Cell;

struct PullCountingTargets<'a> {
    remaining: usize,
    resource: ResourceKey,
    pulls: &'a Cell<usize>,
    exact_hint: bool,
}

impl Iterator for PullCountingTargets<'_> {
    type Item = ResourceKey;

    fn next(&mut self) -> Option<Self::Item> {
        self.remaining = self.remaining.checked_sub(1)?;
        self.pulls.set(self.pulls.get() + 1);
        Some(self.resource.clone())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.exact_hint {
            (self.remaining, Some(self.remaining))
        } else {
            (0, Some(self.remaining))
        }
    }
}

struct RawBudgetTargets<'a> {
    remaining: usize,
    small_count: usize,
    small: ResourceKey,
    long: ResourceKey,
    pulls: &'a Cell<usize>,
    exact_hint: bool,
}

impl Iterator for RawBudgetTargets<'_> {
    type Item = ResourceKey;

    fn next(&mut self) -> Option<Self::Item> {
        self.remaining = self.remaining.checked_sub(1)?;
        self.pulls.set(self.pulls.get() + 1);
        let index = health_change::MAX_AFFECTED_RESOURCES - self.remaining;
        if index <= self.small_count {
            Some(self.small.clone())
        } else {
            Some(self.long.clone())
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.exact_hint {
            (self.remaining, Some(self.remaining))
        } else {
            (0, Some(self.remaining))
        }
    }
}

fn raw_budget_fixture() -> HealthEventFixture {
    HealthEventFixture {
        affected_resources: None,
        ..valid_event_fixture()
    }
}

fn raw_budget_targets<'a>(
    fixture: &HealthEventFixture,
    over_limit: bool,
    exact_hint: bool,
    pulls: &'a Cell<usize>,
) -> RawBudgetTargets<'a> {
    let metadata_bytes = fixture.event_arn.len()
        + fixture.source_id.len()
        + fixture.region.as_str().len()
        + fixture.start.len()
        + fixture.end.as_deref().map_or(0, str::len);
    let target_budget = health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES
        .checked_sub(metadata_bytes)
        .expect("event metadata fits the evidence limit");
    let sample = resource_key();
    let fixed_target_bytes =
        sample.account.as_str().len() + sample.region.as_str().len() + sample.kind.as_str().len();
    let id_bytes = target_budget
        .checked_sub(health_change::MAX_AFFECTED_RESOURCES * fixed_target_bytes)
        .expect("target metadata fits the evidence limit");
    let id_bytes_per_target = id_bytes / health_change::MAX_AFFECTED_RESOURCES;
    let remainder = id_bytes % health_change::MAX_AFFECTED_RESOURCES;
    let long_count = remainder + usize::from(over_limit);
    let small_count = health_change::MAX_AFFECTED_RESOURCES - long_count;

    RawBudgetTargets {
        remaining: health_change::MAX_AFFECTED_RESOURCES,
        small_count,
        small: resource_key_named(&"x".repeat(id_bytes_per_target)),
        long: resource_key_named(&"x".repeat(id_bytes_per_target + 1)),
        pulls,
        exact_hint,
    }
}

fn metadata_bytes(fixture: &HealthEventFixture) -> usize {
    fixture.event_arn.len()
        + fixture.source_id.len()
        + fixture.region.as_str().len()
        + fixture.start.len()
        + fixture.end.as_deref().map_or(0, str::len)
}

fn raw_metadata_budget_fixture(over_limit: bool) -> HealthEventFixture {
    let mut fixture = raw_budget_fixture();
    let metadata_without_start = fixture.event_arn.len()
        + fixture.source_id.len()
        + fixture.region.as_str().len()
        + fixture.end.as_deref().map_or(0, str::len);
    let start_bytes = health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES
        .checked_sub(metadata_without_start)
        .expect("fixed metadata fits the evidence limit")
        + usize::from(over_limit);
    let mut start = String::with_capacity(start_bytes);
    start.extend(std::iter::repeat_n('x', start_bytes));
    fixture.start = start;
    fixture
}

#[test]
fn raw_metadata_limit_rejects_before_publication_and_recovers() {
    for over_limit in [false, true] {
        let previous = health_change::parse_health_change(valid_event())
            .expect("valid event parses")
            .expect("scheduled event is retained");
        assert_eq!(previous.source_id(), "health:record:1");

        let fixture = raw_metadata_budget_fixture(over_limit);
        assert_eq!(
            metadata_bytes(&fixture),
            health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES + usize::from(over_limit)
        );
        let raw_record = fixture.record();
        let expected_error = if over_limit {
            health_change::HealthEvidenceError::TooManyEventEvidenceBytes
        } else {
            health_change::HealthEvidenceError::InvalidTimestamp(
                health_change::TimestampField::Start,
            )
        };
        assert_eq!(
            health_change::parse_health_change(raw_record),
            Err(expected_error)
        );

        let recovery_fixture = HealthEventFixture {
            source_id: String::from("health:record:recovery"),
            ..valid_event_fixture()
        };
        let recovered = health_change::parse_health_change(recovery_fixture.record())
            .expect("valid event parses after rejection")
            .expect("recovery event is retained");
        assert_eq!(recovered.source_id(), "health:record:recovery");
        assert_eq!(
            recovered.affected_resources(),
            Some([resource_key()].as_slice())
        );
        assert_eq!(recovered.start().value(), 1_933_156_800_000);
        assert_eq!(
            recovered.end().map(EpochMillis::value),
            Some(1_933_160_400_000)
        );
    }
}

#[test]
fn raw_health_event_enforces_exact_16_mib_and_plus_one_with_both_size_hints() {
    for exact_hint in [false, true] {
        for over_limit in [false, true] {
            let pulls = Cell::new(0);
            let fixture = raw_budget_fixture();
            let metadata_len = metadata_bytes(&fixture);
            let targets = raw_budget_targets(&fixture, over_limit, exact_hint, &pulls);
            let record = fixture.record().try_with_affected_resources(targets);

            if over_limit {
                assert_eq!(
                    record,
                    Err(health_change::HealthEvidenceError::TooManyAffectedResourceBytes)
                );
            } else {
                let inner_record = record.expect("exact-limit raw event is accepted");
                let event = health_change::parse_health_change(inner_record)
                    .expect("exact-limit raw event parses")
                    .expect("scheduled event retained");
                let retained_target_bytes = event
                    .affected_resources()
                    .expect("explicit target evidence retained")
                    .iter()
                    .map(|target| {
                        target.account.as_str().len()
                            + target.region.as_str().len()
                            + target.kind.as_str().len()
                            + target.id.as_str().len()
                    })
                    .sum::<usize>();
                assert_eq!(
                    retained_target_bytes + metadata_len,
                    health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES
                );
                assert_eq!(
                    event.affected_resources().map(<[_]>::len),
                    Some(health_change::MAX_AFFECTED_RESOURCES)
                );
            }
            assert_eq!(pulls.get(), health_change::MAX_AFFECTED_RESOURCES);
        }
    }
}

#[test]
fn count_limit_precedes_bytes_when_both_are_exceeded_with_exact_and_low_hints() {
    let fixture = raw_budget_fixture();
    let metadata_len = metadata_bytes(&fixture);
    let target_budget = health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES - metadata_len;
    let target_bytes = target_budget / (health_change::MAX_AFFECTED_RESOURCES + 1) + 1;
    let sample = resource_key();
    let fixed_target_bytes =
        sample.account.as_str().len() + sample.region.as_str().len() + sample.kind.as_str().len();
    assert!(target_bytes * health_change::MAX_AFFECTED_RESOURCES <= target_budget);
    assert!(target_bytes * (health_change::MAX_AFFECTED_RESOURCES + 1) > target_budget);
    let target = resource_key_named(&"x".repeat(target_bytes - fixed_target_bytes));

    for exact_hint in [false, true] {
        let pulls = Cell::new(0);
        let result =
            raw_budget_fixture()
                .record()
                .try_with_affected_resources(PullCountingTargets {
                    remaining: health_change::MAX_AFFECTED_RESOURCES + 1,
                    resource: target.clone(),
                    pulls: &pulls,
                    exact_hint,
                });
        assert_eq!(
            result,
            Err(health_change::HealthEvidenceError::TooManyAffectedResources)
        );
        assert_eq!(pulls.get(), health_change::MAX_AFFECTED_RESOURCES + 1);
    }
}

#[test]
fn affected_resource_count_limit_is_incremental_for_low_and_exact_hints() {
    for exact_hint in [false, true] {
        let accepted_pulls = Cell::new(0);
        let accepted = raw_budget_fixture()
            .record()
            .try_with_affected_resources(PullCountingTargets {
                remaining: health_change::MAX_AFFECTED_RESOURCES,
                resource: resource_key(),
                pulls: &accepted_pulls,
                exact_hint,
            })
            .expect("exact affected-resource count accepted");
        let event = health_change::parse_health_change(accepted)
            .expect("valid event")
            .expect("scheduled event");
        assert_eq!(accepted_pulls.get(), health_change::MAX_AFFECTED_RESOURCES);
        assert_eq!(
            event.affected_resources().map(<[_]>::len),
            Some(health_change::MAX_AFFECTED_RESOURCES)
        );

        let rejected_pulls = Cell::new(0);
        let rejected =
            raw_budget_fixture()
                .record()
                .try_with_affected_resources(PullCountingTargets {
                    remaining: health_change::MAX_AFFECTED_RESOURCES + 1,
                    resource: resource_key(),
                    pulls: &rejected_pulls,
                    exact_hint,
                });
        assert_eq!(
            rejected,
            Err(health_change::HealthEvidenceError::TooManyAffectedResources)
        );
        assert_eq!(
            rejected_pulls.get(),
            health_change::MAX_AFFECTED_RESOURCES + 1
        );
    }
}

#[test]
fn direct_scheduled_change_admission_uses_evidence_not_reserved_capacity() {
    let mut source_id = String::with_capacity(health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES + 1);
    source_id.push('x');
    let mut resources = Vec::with_capacity(health_change::MAX_AFFECTED_RESOURCES + 1);
    resources.push(resource_key());

    let start = EpochMillis::new(1_933_156_800_000).expect("valid start");
    let change = health_change::ScheduledChange::new(health_change::ScheduledChangeInput {
        event_arn: health_event_arn("us-west-2", "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_capacity"),
        source_id,
        status: health_change::HealthEventStatus::Scheduled,
        affected_resources: Some(resources),
        region: Region::parse("us-west-2").expect("valid region"),
        start,
        end: Some(EpochMillis::new(1_933_156_800_001).expect("adjacent millisecond")),
    })
    .expect("small evidence payload accepted despite spare input capacity");

    assert_eq!(change.source_id(), "x");
    assert_eq!(
        change.affected_resources(),
        Some([resource_key()].as_slice())
    );
    assert_eq!(change.start().value(), 1_933_156_800_000);
    assert_eq!(
        change.end().map(EpochMillis::value),
        Some(1_933_156_800_001)
    );
}

fn direct_scheduled_change_for_resource_budget(
    exceeds_limit: bool,
) -> Result<health_change::ScheduledChange, health_change::HealthEvidenceError> {
    const SOURCE_ID: &str = "health:record:resource-budget";
    let event_arn = health_event_arn(
        "us-west-2",
        "AWS_EC2_SYSTEM_MAINTENANCE_EVENT_resource_budget",
    );
    let region = Region::parse("us-west-2").expect("valid region");
    let start = EpochMillis::new(1_933_156_800_000).expect("valid start");
    let end = EpochMillis::new(1_933_156_800_001).expect("valid end");
    let metadata_bytes = event_arn.len()
        + SOURCE_ID.len()
        + region.as_str().len()
        + start.value().to_string().len()
        + end.value().to_string().len();
    let target_budget = health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES - metadata_bytes;
    let sample = resource_key();
    let fixed_target_bytes =
        sample.account.as_str().len() + sample.region.as_str().len() + sample.kind.as_str().len();
    let id_bytes = target_budget - health_change::MAX_AFFECTED_RESOURCES * fixed_target_bytes;
    let id_bytes_per_target = id_bytes / health_change::MAX_AFFECTED_RESOURCES;
    let remainder = id_bytes % health_change::MAX_AFFECTED_RESOURCES;
    let short_target = resource_key_named(&"x".repeat(id_bytes_per_target));
    let long_target = resource_key_named(&"x".repeat(id_bytes_per_target + 1));
    let extra_target = exceeds_limit.then(|| {
        resource_key_named(&"x".repeat(id_bytes_per_target + usize::from(remainder > 0) + 1))
    });
    let extra_count = usize::from(exceeds_limit);
    let long_count = remainder.saturating_sub(usize::from(exceeds_limit && remainder > 0));
    let short_count = health_change::MAX_AFFECTED_RESOURCES - long_count - extra_count;
    let resources: Vec<_> = extra_target
        .into_iter()
        .chain(std::iter::repeat_n(long_target, long_count))
        .chain(std::iter::repeat_n(short_target, short_count))
        .collect();

    health_change::ScheduledChange::new(health_change::ScheduledChangeInput {
        event_arn,
        source_id: String::from(SOURCE_ID),
        status: health_change::HealthEventStatus::Scheduled,
        affected_resources: Some(resources),
        region,
        start,
        end: Some(end),
    })
}

#[test]
fn direct_scheduled_change_enforces_exact_16_mib_budget_and_recovers() {
    assert_eq!(
        health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES,
        16 * 1024 * 1024
    );
    let accepted = direct_scheduled_change_for_resource_budget(false)
        .expect("exactly 16 MiB of direct evidence is accepted");
    let resources = accepted
        .affected_resources()
        .expect("explicit targets remain present");
    let retained_bytes = resources
        .iter()
        .map(|resource| {
            resource.account.as_str().len()
                + resource.region.as_str().len()
                + resource.kind.as_str().len()
                + resource.id.as_str().len()
        })
        .sum::<usize>();
    let metadata_bytes = accepted.event_arn().len()
        + accepted.source_id().len()
        + accepted.region().as_str().len()
        + accepted.start().value().to_string().len()
        + accepted
            .end()
            .expect("end remains present")
            .value()
            .to_string()
            .len();
    assert_eq!(resources.len(), health_change::MAX_AFFECTED_RESOURCES);
    assert_eq!(retained_bytes + metadata_bytes, 16 * 1024 * 1024);
    assert_eq!(
        direct_scheduled_change_for_resource_budget(true),
        Err(health_change::HealthEvidenceError::TooManyAffectedResourceBytes)
    );
    assert_eq!(
        direct_scheduled_change_for_resource_budget(false),
        Ok(accepted)
    );
}

#[test]
fn paged_affected_resources_retain_101_targets_and_enforce_4096_bound() {
    let targets: Vec<_> = (0..101)
        .map(|index| resource_key_named(&format!("n{index}")))
        .collect();
    let event = raw_budget_fixture()
        .record()
        .try_with_affected_resources(targets.chunks(100).flat_map(|page| page.iter().cloned()))
        .expect("all paged targets retained");
    let changes = health_change::parse_health_batch([event]).expect("101 target event parsed");

    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].affected_resources(), Some(targets.as_slice()));
}
#[test]
fn byte_limit_precedes_count_limit_with_exact_and_low_size_hints() {
    let fixture = raw_budget_fixture();
    let metadata_len = metadata_bytes(&fixture);
    let target = resource_key_named(&"x".repeat(4096));
    let target_bytes = target.account.as_str().len()
        + target.region.as_str().len()
        + target.kind.as_str().len()
        + target.id.as_str().len();
    let expected_pulls =
        (health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES - metadata_len) / target_bytes + 1;
    assert!(expected_pulls < health_change::MAX_AFFECTED_RESOURCES);

    for exact_hint in [false, true] {
        let pulls = Cell::new(0);
        let result =
            raw_budget_fixture()
                .record()
                .try_with_affected_resources(PullCountingTargets {
                    remaining: health_change::MAX_AFFECTED_RESOURCES + 1,
                    resource: target.clone(),
                    pulls: &pulls,
                    exact_hint,
                });

        assert_eq!(
            result,
            Err(health_change::HealthEvidenceError::TooManyAffectedResourceBytes)
        );
        assert_eq!(pulls.get(), expected_pulls);

        let count_pulls = Cell::new(0);
        let next_result =
            raw_budget_fixture()
                .record()
                .try_with_affected_resources(PullCountingTargets {
                    remaining: health_change::MAX_AFFECTED_RESOURCES + 1,
                    resource: resource_key(),
                    pulls: &count_pulls,
                    exact_hint,
                });
        assert_eq!(
            next_result,
            Err(health_change::HealthEvidenceError::TooManyAffectedResources)
        );
        assert_eq!(count_pulls.get(), health_change::MAX_AFFECTED_RESOURCES + 1);
    }
}

#[test]
fn repeated_affected_resource_setter_rejects_before_pulling() {
    let record = raw_budget_fixture()
        .record()
        .try_with_affected_resources([resource_key()])
        .expect("first affected-resource setter succeeds");
    let pulls = Cell::new(0);
    let repeated = record.try_with_affected_resources(PullCountingTargets {
        remaining: 1,
        resource: resource_key(),
        pulls: &pulls,
        exact_hint: true,
    });

    assert_eq!(
        repeated,
        Err(health_change::HealthEvidenceError::AffectedResourcesAlreadySet)
    );
    assert_eq!(pulls.get(), 0);
}

#[test]
fn repeated_empty_affected_resource_setter_rejects_before_pulling() {
    let record = raw_budget_fixture()
        .record()
        .try_with_affected_resources(std::iter::empty::<ResourceKey>())
        .expect("first empty affected-resource setter succeeds");
    let pulls = Cell::new(0);
    let repeated = record.try_with_affected_resources(PullCountingTargets {
        remaining: 1,
        resource: resource_key(),
        pulls: &pulls,
        exact_hint: true,
    });

    assert_eq!(
        repeated,
        Err(health_change::HealthEvidenceError::AffectedResourcesAlreadySet)
    );
    assert_eq!(pulls.get(), 0);
}
