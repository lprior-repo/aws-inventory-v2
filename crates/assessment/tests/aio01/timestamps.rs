use super::{
    HealthEventFixture, build_calendar_entries, health_change, resource_key, valid_event_fixture,
};
use inventory_assessment::ops::health_change::{
    HealthEvidenceError, TimestampField, parse_health_change,
};

#[test]
fn present_empty_end_after_valid_prefix_reports_field_and_recovers_with_absent_end() {
    let malformed = HealthEventFixture {
        source_id: String::from("health:record:empty-end"),
        end: Some(String::new()),
        ..valid_event_fixture()
    }
    .record();

    assert_eq!(
        health_change::parse_health_batch_report([valid_event_fixture().record(), malformed]),
        Err(health_change::HealthBatchError {
            record_index: 1,
            stage: health_change::HealthBatchStage::Timestamp,
            source: HealthEvidenceError::InvalidTimestamp(TimestampField::End),
        })
    );

    let recovered = HealthEventFixture {
        source_id: String::from("health:record:empty-end-recovery"),
        affected_resources: None,
        end: None,
        ..valid_event_fixture()
    }
    .record();
    let changes = health_change::parse_health_batch_report([recovered])
        .expect("fresh absent-end batch recovers after the malformed batch");

    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].source_id(), "health:record:empty-end-recovery");
    assert_eq!(changes[0].start().value(), 1_933_156_800_000);
    assert_eq!(changes[0].end(), None);

    let calendar = build_calendar_entries(&changes, &[], &[], &[])
        .expect("fresh absent-end event reaches the calendar");
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = calendar.dated().first().expect("calendar retains recovery");
    assert_eq!(entry.source_id, "health:record:empty-end-recovery");
    assert_eq!(
        entry.instant.map(|instant| instant.value()),
        Some(1_933_156_800_000)
    );
    assert_eq!(entry.end_instant, None);
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config {
        rng_seed: proptest::test_runner::RngSeed::Fixed(3101),
        ..proptest::test_runner::Config::default()
    })]
    #[test]
    fn exact_fractional_offsets_keep_optional_ends_and_targets(
        millis in 0_u16..1000, zeros in 0_usize..16, end in proptest::bool::ANY, targets in proptest::bool::ANY
    ) {
        let input = HealthEventFixture {
            start: format!("2031-04-05T14:00:00.{millis:03}{}+02:00", "0".repeat(zeros)),
            end: end.then(|| "2031-04-05T13:00:00.000000Z".to_owned()),
            affected_resources: targets.then(|| vec![resource_key()]),
            ..valid_event_fixture()
        }
        .record();
        let event = parse_health_change(input)?.expect("scheduled event retained");
        proptest::prop_assert_eq!(event.start().value(), 1_933_156_800_000 + i64::from(millis));
        proptest::prop_assert_eq!(event.end().map(|t| t.value()), end.then_some(1_933_160_400_000));
        let expected = [resource_key()];
        proptest::prop_assert_eq!(event.affected_resources(), targets.then_some(expected.as_slice()));
    }

    #[test]
    fn finer_fractional_offsets_are_rejected_in_either_timestamp_field(
        millis in 0_u16..1000, zeros in 0_usize..16, digit in 1_u8..10
    ) {
        let invalid = format!("2031-04-05T14:30:00.{millis:03}{}{digit}+02:00", "0".repeat(zeros));
        let bad_start = HealthEventFixture {
            start: invalid.clone(),
            ..valid_event_fixture()
        };
        let bad_end = HealthEventFixture {
            end: Some(invalid),
            ..valid_event_fixture()
        };
        for (fixture, field) in [(bad_start, TimestampField::Start), (bad_end, TimestampField::End)] {
            proptest::prop_assert_eq!(
                parse_health_change(fixture.record()),
                Err(HealthEvidenceError::InvalidTimestamp(field))
            );
        }
    }
}
