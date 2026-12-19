use super::{
    HealthEventFixture, build_calendar_entries, health_change, health_event_arn,
    resource_key_named, valid_event_fixture,
};
use inventory_assessment::ops::maintenance_calendar::{CalendarBuild, CalendarTarget};
use inventory_core::inventory::ResourceKey;

const PRIMARY_TARGET_COUNT: usize = 2049;

fn batch_fixtures() -> [HealthEventFixture; 2] {
    [
        HealthEventFixture {
            event_arn: health_event_arn("us-west-2", "capacity-first"),
            source_id: String::from("health:capacity:first"),
            affected_resources: None,
            ..valid_event_fixture()
        },
        HealthEventFixture {
            event_arn: health_event_arn("us-west-2", "capacity-second"),
            source_id: String::from("health:capacity:second"),
            affected_resources: None,
            ..valid_event_fixture()
        },
    ]
}

fn fixture_metadata_bytes(fixture: &HealthEventFixture) -> usize {
    fixture.event_arn.len()
        + fixture.source_id.len()
        + fixture.region.as_str().len()
        + fixture.start.len()
        + fixture.end.as_deref().map_or(0, str::len)
}

fn resource_bytes(resource: &ResourceKey) -> usize {
    resource.account.as_str().len()
        + resource.region.as_str().len()
        + resource.kind.as_str().len()
        + resource.id.as_str().len()
}

fn capacity_batch(over_limit: bool) -> [health_change::HealthEventRecord; 2] {
    let fixtures = batch_fixtures();
    let total_targets = health_change::MAX_HEALTH_BATCH_TARGETS;
    let remaining_targets = total_targets - PRIMARY_TARGET_COUNT;
    let fixed_target_bytes = resource_bytes(&resource_key_named("fixed")) - "fixed".len();
    let metadata_bytes = fixtures.iter().map(fixture_metadata_bytes).sum::<usize>();
    let id_bytes = health_change::MAX_HEALTH_BATCH_EVIDENCE_BYTES
        .checked_sub(metadata_bytes + fixed_target_bytes * total_targets)
        .expect("public batch evidence cap fits fixture metadata");
    let prefix_bytes = "target-0000-".len() * total_targets;
    let additional_id_bytes = id_bytes
        .checked_sub(prefix_bytes)
        .expect("unique target prefixes fit the batch evidence budget");
    let extra_per_target = additional_id_bytes / total_targets;
    let extra_remainder = additional_id_bytes % total_targets;
    let mut first_targets = Vec::with_capacity(PRIMARY_TARGET_COUNT);
    let mut second_targets = Vec::with_capacity(remaining_targets);
    let mut first_bytes = 0usize;
    let mut second_bytes = 0usize;

    for index in 0..total_targets {
        let mut id = format!("target-{:04}-", total_targets - 1 - index);
        let extra = extra_per_target + usize::from(index < extra_remainder);
        id.push_str(&"x".repeat(extra + usize::from(over_limit && index + 1 == total_targets)));
        let target = resource_key_named(&id);
        let bytes = resource_bytes(&target);
        if index < PRIMARY_TARGET_COUNT {
            first_bytes += bytes;
            first_targets.push(target);
        } else {
            second_bytes += bytes;
            second_targets.push(target);
        }
    }

    assert_eq!(
        metadata_bytes + first_bytes + second_bytes,
        health_change::MAX_HEALTH_BATCH_EVIDENCE_BYTES + usize::from(over_limit)
    );
    assert!(
        fixture_metadata_bytes(&fixtures[0]) + first_bytes
            <= health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES
    );
    assert!(
        fixture_metadata_bytes(&fixtures[1]) + second_bytes
            <= health_change::MAX_HEALTH_EVENT_EVIDENCE_BYTES
    );

    let [first_fixture, second_fixture] = fixtures;
    let first = first_fixture
        .record()
        .try_with_affected_resources(first_targets)
        .expect("first scheduled event is within its public evidence cap");
    let second = second_fixture
        .record()
        .try_with_affected_resources(second_targets)
        .expect("second scheduled event is within its public evidence cap");
    [first, second]
}

fn assert_calendar_targets(
    calendar: &CalendarBuild<'_>,
    expected: [(&str, &str, usize, usize); 2],
) {
    assert_eq!(calendar.dated().len(), expected.len());
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());

    for (source_id, event_id, target_count, first_target_index) in expected {
        let entry = calendar
            .dated()
            .iter()
            .find(|entry| entry.source_id == source_id)
            .expect("published health source is visible");
        let arn = health_event_arn("us-west-2", event_id);
        match &entry.target {
            CalendarTarget::HealthChange {
                event_arn,
                region,
                resources,
            } => {
                assert_eq!(*event_arn, arn);
                assert_eq!(region.as_str(), "us-west-2");
                let targets = resources.expect("affected target evidence remains present");
                assert_eq!(targets.len(), target_count);
                assert!(targets.iter().enumerate().all(|(offset, target)| {
                    let ordinal =
                        health_change::MAX_HEALTH_BATCH_TARGETS - 1 - first_target_index - offset;
                    let expected_prefix = format!("target-{ordinal:04}-");
                    target.id.as_str().starts_with(&expected_prefix)
                }));
                assert!(
                    targets
                        .windows(2)
                        .all(|pair| pair[0].id.as_str() > pair[1].id.as_str())
                );
            }
            _ => assert!(false, "calendar changed the health target kind"),
        }
    }
}

#[test]
fn batch_exact_byte_limit_retains_2049_ordered_targets_and_recovers_after_one_over() {
    let accepted = health_change::parse_health_batch(capacity_batch(false))
        .expect("exact public batch byte and target limits are accepted");
    assert_eq!(accepted.len(), 2);
    assert_eq!(
        accepted[0].affected_resources().map(<[_]>::len),
        Some(PRIMARY_TARGET_COUNT)
    );
    assert_eq!(
        accepted[1].affected_resources().map(<[_]>::len),
        Some(health_change::MAX_HEALTH_BATCH_TARGETS - PRIMARY_TARGET_COUNT)
    );

    let mut calendar = build_calendar_entries(&accepted, &[], &[], &[])
        .expect("exact-limit target evidence reaches the calendar consumer");
    let published = [
        (
            "health:capacity:first",
            "capacity-first",
            PRIMARY_TARGET_COUNT,
            0,
        ),
        (
            "health:capacity:second",
            "capacity-second",
            health_change::MAX_HEALTH_BATCH_TARGETS - PRIMARY_TARGET_COUNT,
            PRIMARY_TARGET_COUNT,
        ),
    ];
    assert_calendar_targets(&calendar, published);

    let error = health_change::parse_health_batch_report(capacity_batch(true))
        .expect_err("one byte above the public aggregate evidence cap is rejected");
    assert_eq!(error.record_index, 1);
    assert_eq!(error.stage, health_change::HealthBatchStage::BatchBudget);
    assert_eq!(
        error.source,
        health_change::HealthEvidenceError::TooManyBatchEvidenceBytes
    );
    assert_calendar_targets(&calendar, published);

    let recovery = HealthEventFixture {
        event_arn: health_event_arn("us-west-2", "capacity-recovery"),
        source_id: String::from("health:capacity:recovery"),
        affected_resources: Some(vec![
            resource_key_named("recovery-1"),
            resource_key_named("recovery-2"),
        ]),
        ..valid_event_fixture()
    }
    .record();
    let recovered = health_change::parse_health_batch([recovery])
        .expect("a fresh bounded batch recovers after rejection");
    calendar
        .replace(&recovered, &[], &[], &[])
        .expect("recovery replaces previously published evidence");
    assert_eq!(calendar.dated().len(), 1);
    assert!(
        calendar
            .dated()
            .iter()
            .all(|entry| entry.source_id == "health:capacity:recovery")
    );
    let entry = &calendar.dated()[0];
    match &entry.target {
        CalendarTarget::HealthChange { resources, .. } => {
            assert_eq!(
                resources.expect("recovered targets remain visible"),
                [
                    resource_key_named("recovery-1"),
                    resource_key_named("recovery-2")
                ]
                .as_slice()
            );
        }
        _ => assert!(false, "recovered calendar row is not a health change"),
    }
}
