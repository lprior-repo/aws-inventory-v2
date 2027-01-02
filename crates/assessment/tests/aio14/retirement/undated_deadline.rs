use super::super::{
    CalendarSignalKind, CalendarTarget, HEALTH_ARN, HealthEventStatus, ScheduledChange,
    ScheduledChangeInput, UndatedCause,
};
use inventory_assessment::ops::maintenance_calendar::{CalendarBuild, UndatedSignal};
use inventory_core::inventory::{EpochMillis, Region};

fn health_change(start: EpochMillis, deadline: EpochMillis) -> ScheduledChange {
    ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_ARN.to_owned(),
        source_id: "health:undated-deadline".to_owned(),
        status: HealthEventStatus::Unknown,
        affected_resources: None,
        region: Region::parse("us-east-1").expect("valid test region"),
        start,
        end: Some(deadline),
    })
    .expect("valid scheduled change")
}

#[test]
fn unrepresentable_health_rows_sort_by_deadline_through_repeated_replace() {
    let start = EpochMillis::new(253_402_300_800_000).expect("valid start instant");
    let early_deadline = EpochMillis::new(253_402_300_800_010).expect("valid early deadline");
    let late_deadline = EpochMillis::new(253_402_300_800_020).expect("valid late deadline");
    let forward = [
        health_change(start, early_deadline),
        health_change(start, late_deadline),
    ];
    let reverse = [forward[1].clone(), forward[0].clone()];
    let expected_region = Region::parse("us-east-1").expect("valid expected region");
    let expected = [
        UndatedSignal {
            instant: Some(start),
            end_instant: Some(early_deadline),
            kind: CalendarSignalKind::HealthChange {
                category: super::super::HealthEventCategory::ScheduledChange,
                status: HealthEventStatus::Unknown,
                delivery: Default::default(),
            },
            source_id: "health:undated-deadline",
            cause: UndatedCause::UnrepresentableInstant,
            target: CalendarTarget::HealthChange {
                event_arn: HEALTH_ARN,
                region: &expected_region,
                resources: None,
            },
        },
        UndatedSignal {
            instant: Some(start),
            end_instant: Some(late_deadline),
            kind: CalendarSignalKind::HealthChange {
                category: super::super::HealthEventCategory::ScheduledChange,
                status: HealthEventStatus::Unknown,
                delivery: Default::default(),
            },
            source_id: "health:undated-deadline",
            cause: UndatedCause::UnrepresentableInstant,
            target: CalendarTarget::HealthChange {
                event_arn: HEALTH_ARN,
                region: &expected_region,
                resources: None,
            },
        },
    ];
    let mut calendar = CalendarBuild::default();

    for changes in [&forward[..], &reverse[..], &forward[..]] {
        calendar
            .replace(changes, &[], &[], &[])
            .expect("unrepresentable health rows remain valid undated signals");

        assert!(calendar.dated().is_empty());
        assert_eq!(calendar.undated(), expected.as_slice());
        assert!(calendar.rejected().is_empty());
    }
}
