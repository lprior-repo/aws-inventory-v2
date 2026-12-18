use super::{MAX_SOURCE_ID_BYTES, calendar};
use inventory_assessment::ops::calendar::{LifecycleInputError, parse_date};
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuildError, CalendarSignalKind, CalendarTarget, LifecycleSignal,
    MAX_RETIREMENT_KEY_BYTES, UndatedCause, UndatedRetirementSignal, build_calendar_entries,
};
use inventory_assessment::ops::service_retirement::{
    RetirementInputError, RetirementNoticeRecord, parse_retirement_notice,
};
use std::error::Error;

#[path = "retirement/undated_deadline.rs"]
mod undated_deadline;

fn assert_mixed_retirement_calendar(
    calendar: &inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_>,
    dated_resource: &str,
    undated_resource: &str,
) {
    let expected_date = parse_date("2031-04-05").expect("valid expected date");

    assert_eq!(calendar.dated().len(), 1);
    assert_eq!(calendar.dated()[0].source_id, "dated");
    assert_eq!(calendar.dated()[0].date, expected_date);
    assert_eq!(calendar.dated()[0].kind, CalendarSignalKind::Retirement);
    assert!(matches!(
        &calendar.dated()[0].target,
        CalendarTarget::Retirement {
            service,
            feature_version,
            resource: Some(resource),
        } if service.as_str() == "service"
            && feature_version.as_str() == "v1"
            && resource.as_str() == dated_resource
    ));

    assert!(calendar.rejected().is_empty());
    assert_eq!(calendar.undated().len(), 1);
    assert_eq!(calendar.undated()[0].source_id, "undated");
    assert_eq!(calendar.undated()[0].cause, UndatedCause::UnknownDate);
    assert_eq!(calendar.undated()[0].kind, CalendarSignalKind::Retirement);
    assert!(matches!(
        &calendar.undated()[0].target,
        CalendarTarget::UndatedRetirement {
            service,
            feature_version,
            resource: Some(resource),
        } if *service == "service"
            && *feature_version == "v1"
            && *resource == undated_resource
    ));
}

fn dated_retirement_has_the_larger_sort_key(large_resource: &str) {
    let dated_record = RetirementNoticeRecord {
        notice_id: "dated",
        service: "service",
        feature_version: "v1",
        resource: Some(&large_resource[..MAX_RETIREMENT_KEY_BYTES - 31]),
        effective: Some("2031-04-05"),
    };
    let dated = [parse_retirement_notice(&dated_record).expect("valid dated retirement")];
    let undated_resource = "r";
    let undated_record = RetirementNoticeRecord {
        notice_id: "undated",
        service: "service",
        feature_version: "v1",
        resource: Some(undated_resource),
        effective: None,
    };
    let undated = UndatedRetirementSignal::parse(&undated_record)
        .expect("valid undated retirement")
        .expect("missing effective date remains undated");
    let lifecycle = [LifecycleSignal::UndatedRetirement(&undated)];

    let at_limit = build_calendar_entries(&[], &lifecycle, &[], &dated)
        .expect("mixed retirement keys at the aggregate limit are admitted");
    assert_mixed_retirement_calendar(
        &at_limit,
        &large_resource[..MAX_RETIREMENT_KEY_BYTES - 31],
        undated_resource,
    );

    let over_limit_resource = "rr";
    let over_limit_record = RetirementNoticeRecord {
        resource: Some(over_limit_resource),
        ..undated_record
    };
    let over_limit_signal = UndatedRetirementSignal::parse(&over_limit_record)
        .expect("individual undated retirement key is valid")
        .expect("missing effective date remains undated");
    let over_limit_lifecycle = [LifecycleSignal::UndatedRetirement(&over_limit_signal)];
    assert_eq!(
        build_calendar_entries(&[], &over_limit_lifecycle, &[], &dated),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES,
        })
    );

    let recovered = build_calendar_entries(&[], &lifecycle, &[], &dated)
        .expect("exact-limit calendar recovers after over-limit rejection");
    assert_eq!(recovered, at_limit);
}

fn undated_retirement_has_the_larger_sort_key(large_resource: &str) {
    let dated_resource = "rrr";
    let dated_record = RetirementNoticeRecord {
        notice_id: "dated",
        service: "service",
        feature_version: "v1",
        resource: Some(dated_resource),
        effective: Some("2031-04-05"),
    };
    let dated = [parse_retirement_notice(&dated_record).expect("valid dated retirement")];
    let undated_record = RetirementNoticeRecord {
        notice_id: "undated",
        service: "service",
        feature_version: "v1",
        resource: Some(&large_resource[..MAX_RETIREMENT_KEY_BYTES - 33]),
        effective: None,
    };
    let undated = UndatedRetirementSignal::parse(&undated_record)
        .expect("valid undated retirement")
        .expect("missing effective date remains undated");
    let lifecycle = [LifecycleSignal::UndatedRetirement(&undated)];

    let at_limit = build_calendar_entries(&[], &lifecycle, &[], &dated)
        .expect("mixed retirement keys at the aggregate limit are admitted");
    assert_mixed_retirement_calendar(
        &at_limit,
        dated_resource,
        &large_resource[..MAX_RETIREMENT_KEY_BYTES - 33],
    );

    let over_limit_resource = "rrrr";
    let over_limit_record = RetirementNoticeRecord {
        resource: Some(over_limit_resource),
        ..dated_record
    };
    let over_limit_dated =
        [parse_retirement_notice(&over_limit_record).expect("valid dated retirement")];
    assert_eq!(
        build_calendar_entries(&[], &lifecycle, &[], &over_limit_dated),
        Err(CalendarBuildError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES,
        })
    );

    let recovered = build_calendar_entries(&[], &lifecycle, &[], &dated)
        .expect("exact-limit calendar recovers after over-limit rejection");
    assert_eq!(recovered, at_limit);
}

#[test]
fn public_mixed_retirement_budget_accepts_exact_cap_and_rejects_cap_plus_one_with_either_partition_larger()
 {
    let large_resource = "r".repeat(MAX_RETIREMENT_KEY_BYTES - 31);
    dated_retirement_has_the_larger_sort_key(&large_resource);
    undated_retirement_has_the_larger_sort_key(&large_resource);
}

#[test]
fn calendar_retains_every_admitted_retirement_id() -> Result<(), Box<dyn Error>> {
    for size in [MAX_SOURCE_ID_BYTES, MAX_SOURCE_ID_BYTES + 1] {
        let id = "x".repeat(size);
        let record = RetirementNoticeRecord {
            service: "test-service",
            feature_version: "test-v1",
            notice_id: &id,
            effective: Some("2031-04-05"),
            resource: None,
        };
        let notices = [parse_retirement_notice(&record)?];
        let missing = RetirementNoticeRecord {
            effective: None,
            ..record
        };
        let signal = UndatedRetirementSignal::parse(&missing)?.ok_or("lost undated notice")?;
        let lifecycle = [LifecycleSignal::UndatedRetirement(&signal)];
        let result = calendar(&[], &lifecycle, &[], &notices);
        let ([dated], [undated]) = (result.dated(), result.undated()) else {
            return Err("retirement evidence was dropped or duplicated".into());
        };
        assert_eq!(dated.source_id, id);
        assert_eq!(dated.date, parse_date("2031-04-05")?);
        assert_eq!(undated.source_id, id);
        assert_eq!(undated.cause, UndatedCause::UnknownDate);
        assert!(result.rejected().is_empty());
    }
    Ok(())
}

#[test]
fn undated_retirement_remains_distinguishable_and_malformed_is_rejected() {
    let dated_record = RetirementNoticeRecord {
        service: "test-service",
        feature_version: "test-v1",
        notice_id: "notice-dated",
        effective: Some("2031-04-05"),
        resource: Some("resource-1"),
    };
    let dated = parse_retirement_notice(&dated_record).expect("valid dated retirement");
    let dated_retirements = [dated];
    let successful = calendar(&[], &[], &[], &dated_retirements);
    assert_eq!(successful.dated().len(), 1);
    assert!(successful.undated().is_empty());
    assert!(successful.rejected().is_empty());
    assert_eq!(successful.dated()[0].source_id, "notice-dated");

    let record = RetirementNoticeRecord {
        service: "test-service",
        feature_version: "test-v1",
        notice_id: "notice-undated",
        effective: None,
        resource: Some("resource-1"),
    };
    let signal = UndatedRetirementSignal::parse(&record)
        .expect("well-formed undated retirement")
        .expect("missing effective date is retained as undated");
    let lifecycle = [LifecycleSignal::UndatedRetirement(&signal)];

    let result = calendar(&[], &lifecycle, &[], &[]);

    assert!(result.dated().is_empty());
    assert_eq!(result.undated().len(), 1);
    assert!(result.rejected().is_empty());
    assert_eq!(result.undated()[0].source_id, "notice-undated");
    assert_eq!(result.undated()[0].cause, UndatedCause::UnknownDate);
    assert_eq!(result.undated()[0].kind, CalendarSignalKind::Retirement);
    assert_eq!(
        result.undated()[0].target,
        CalendarTarget::UndatedRetirement {
            service: "test-service",
            feature_version: "test-v1",
            resource: Some("resource-1"),
        }
    );

    let malformed = RetirementNoticeRecord {
        effective: Some("2031-02-30"),
        ..record
    };
    assert_eq!(
        UndatedRetirementSignal::parse(&malformed).unwrap_err(),
        RetirementInputError::Date(LifecycleInputError::InvalidDate)
    );
}
