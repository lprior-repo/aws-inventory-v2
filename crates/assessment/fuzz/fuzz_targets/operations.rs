#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::ops::{
    calendar::MilestoneKind,
    certificate_expiry::{
        CertificateBatchError, CertificateEvidence, CertificateEvidenceError, CertificateExpiry,
        CertificateExpirySource, CertificateExpiryValue, parse_certificate_expiries,
        parse_certificate_expiry,
    },
    health_change::{
        HealthEventCategory, HealthEventRecord, HealthEventRecordInput, HealthEventStatus,
        HealthEvidenceError, ScheduledChange, TimestampField, parse_health_change,
    },
    instant::{InstantError, parse_utc},
    maintenance_calendar::{
        CalendarSignalKind, CalendarTarget, LifecycleSignal, UndatedCause, build_calendar_entries,
    },
};
use inventory_core::inventory::{EpochMillis, Region};
use libfuzzer_sys::fuzz_target;
use time::{Date, Month, OffsetDateTime, Time, format_description::well_known::Rfc3339};

const WITNESS_EVENT_ARN: &str = "arn:aws:health:us-east-1::event/EC2/AWS_EC2_INSTANCE_RETIREMENT/AWS_EC2_INSTANCE_RETIREMENT_1234567890";
static DETERMINISTIC_WITNESSES: std::sync::OnceLock<()> = std::sync::OnceLock::new();

fn scheduled_record(
    event_arn: &str,
    start: &str,
    end: Option<&str>,
) -> Result<HealthEventRecord, HealthEvidenceError> {
    HealthEventRecord::new(HealthEventRecordInput {
        event_arn: event_arn.into(),
        source_id: "health:record".into(),
        category: HealthEventCategory::ScheduledChange,
        status: HealthEventStatus::Scheduled,
        region: Region::parse("us-east-1").expect("valid region"),
        start: start.into(),
        end: end.map(str::to_owned),
    })
}

fn certificate_evidence(certificate_id: &str, not_after: Option<String>) -> CertificateEvidence {
    CertificateEvidence {
        certificate_id: certificate_id.into(),
        not_after,
        source: CertificateExpirySource::new("acm".into()).expect("valid source"),
    }
}

fn assert_deterministic_witnesses() {
    let start = "2031-04-05T14:00:00.125+02:00";
    let end = "2031-04-05T15:00:00.125+02:00";
    let expected_start = EpochMillis::new(1_933_156_800_125).expect("valid witness instant");
    let expected_end = EpochMillis::new(1_933_160_400_125).expect("valid witness instant");
    assert_eq!(parse_utc(start), Ok(expected_start));
    let mut boundary = String::from("2031-04-05T12:00:00.125");
    boundary.push_str(&"0".repeat(255 - boundary.len()));
    boundary.push('Z');
    let accepted = parse_fuzz_expiry(&boundary, true).expect("256-byte expiry");
    assert_eq!(
        accepted.expiry(),
        CertificateExpiryValue::Known(expected_start)
    );
    boundary.insert(255, '0');
    assert!(parse_fuzz_expiry(&boundary, true).is_none());

    let expiry = parse_certificate_expiry(CertificateEvidence {
        certificate_id: "cert".into(),
        not_after: Some(start.into()),
        source: CertificateExpirySource::new("acm".into()).expect("valid source"),
    })
    .expect("offset expiry is valid");
    assert_eq!(
        expiry.expiry(),
        CertificateExpiryValue::Known(expected_start)
    );

    let event = parse_health_change(
        scheduled_record(WITNESS_EVENT_ARN, start, Some(end)).expect("valid witness event record"),
    )
    .expect("offset event is valid")
    .expect("scheduled event is retained");
    assert_eq!(event.event_arn(), WITNESS_EVENT_ARN);
    assert_eq!(event.start(), expected_start);
    assert_eq!(event.end(), Some(expected_end));

    let submillisecond = "2031-04-05T12:00:00.0005Z";
    assert_eq!(parse_utc(submillisecond), Err(InstantError::Precision));
    assert_eq!(
        parse_certificate_expiry(CertificateEvidence {
            certificate_id: "cert".into(),
            not_after: Some(submillisecond.into()),
            source: CertificateExpirySource::new("acm".into()).expect("valid source"),
        }),
        Err(CertificateEvidenceError::InvalidTimestamp)
    );
    assert_eq!(
        scheduled_record(WITNESS_EVENT_ARN, submillisecond, None).and_then(parse_health_change),
        Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start))
    );
    assert_eq!(
        scheduled_record(
            WITNESS_EVENT_ARN,
            "2031-04-05T12:00:00Z",
            Some(submillisecond),
        )
        .and_then(parse_health_change),
        Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End))
    );

    for arn in [
        "arn:aws:health:::event/EC2/TYPE/ID",
        "arn:aws:health:global::event/EC2/TYPE/ID",
        "arn:aws:health:us-east-1:123456789012:event/EC2/TYPE/ID",
    ] {
        assert!(scheduled_record(arn, "2031-04-05T12:00:00Z", None).is_ok());
    }
    for arn in [
        "arn:aws:health:us west:bogus:event/EC2/TYPE/ID",
        "arn:aws:health:us--west-2::event/EC2/TYPE/ID",
        "arn:aws:health:us-east-1:12345678901:event/EC2/TYPE/ID",
        "arn:aws:health:us-east-1:12345678901x:event/EC2/TYPE/ID",
        "arn:aws:health:us-east-1:1234567890123:event/EC2/TYPE/ID",
    ] {
        assert_eq!(
            scheduled_record(arn, "2031-04-05T12:00:00Z", None),
            Err(HealthEvidenceError::InvalidEventArn),
            "{arn}"
        );
    }

    assert_seeded_health_timestamps(&expiry);
    let missing = parse_certificate_expiry(CertificateEvidence {
        certificate_id: "missing-cert".into(),
        not_after: None,
        source: CertificateExpirySource::new("acm:missing".into()).expect("valid source"),
    })
    .expect("absence is not a malformed timestamp");
    assert_eq!(missing.expiry(), CertificateExpiryValue::Unknown);
    assert_calendar_projection(&missing, &event);
    assert_empty_expiry_presence_distinction(&event);
    let absent_empty = parse_fuzz_expiry("", false).expect("absence remains unknown");
    assert_eq!(absent_empty.expiry(), CertificateExpiryValue::Unknown);
    assert_calendar_projection(&absent_empty, &event);
    assert_eq!(parse_fuzz_expiry("", true), None);
    let mut payload = *b"\x002031-04-05T12:00:00Z2031-04-05T12:00:00Z2031-04-06T12:00:00Z";
    assert_eq!(
        exercise_input(&payload),
        Some(CertificateExpiryValue::Unknown)
    );
    payload[0] = 1;
    assert_eq!(
        exercise_input(&payload),
        Some(CertificateExpiryValue::Known(
            EpochMillis::new(1_933_156_800_000).expect("known April 5 expiry"),
        )),
    );
}

fn assert_empty_expiry_presence_distinction(event: &ScheduledChange) {
    let prefix_timestamp = "2031-04-05T12:00:00Z";
    let prefix = certificate_evidence("prefix", Some(prefix_timestamp.into()));
    let mut absent =
        parse_certificate_expiries(vec![prefix, certificate_evidence("missing", None)])
            .expect("missing expiry remains representable in a collected batch");
    assert_eq!(absent.len(), 2);
    let missing = absent.pop().expect("missing expiry record is retained");
    let retained_prefix = absent.pop().expect("valid prefix record is retained");
    assert_eq!(missing.expiry(), CertificateExpiryValue::Unknown);
    assert_eq!(
        retained_prefix.expiry(),
        CertificateExpiryValue::Known(parse_utc(prefix_timestamp).expect("valid prefix timestamp"))
    );
    assert_calendar_projection(&missing, event);

    assert_eq!(
        parse_certificate_expiries(vec![
            certificate_evidence("prefix", Some(prefix_timestamp.into())),
            certificate_evidence("present-empty", Some(String::new())),
        ]),
        Err(CertificateBatchError::Invalid {
            index: 1,
            source: CertificateEvidenceError::InvalidTimestamp,
        })
    );

    let mut recovered =
        parse_certificate_expiries(vec![certificate_evidence("recovered-missing", None)])
            .expect("a failed collection does not affect later absence");
    let recovered_missing = recovered.pop().expect("recovered record is retained");
    assert_eq!(recovered_missing.expiry(), CertificateExpiryValue::Unknown);
    assert_calendar_projection(&recovered_missing, event);
}

fn parse_fuzz_expiry(expiry_input: &str, present: bool) -> Option<CertificateExpiry> {
    const PREFIX_TIMESTAMP: &str = "2031-04-05T12:00:00Z";
    let not_after = present.then_some(expiry_input);
    let expected = match not_after {
        None => Ok(CertificateExpiryValue::Unknown),
        Some(value) => parse_utc(value)
            .map(CertificateExpiryValue::Known)
            .map_err(|_| CertificateEvidenceError::InvalidTimestamp),
    };
    let batch = parse_certificate_expiries(vec![
        certificate_evidence("prefix", Some(PREFIX_TIMESTAMP.into())),
        certificate_evidence("cert", not_after.map(str::to_owned)),
    ]);

    match (expected, batch) {
        (Ok(expected), Ok(mut expiries)) => {
            assert_eq!(expiries.len(), 2);
            let certificate = expiries.pop().expect("fuzz expiry is retained");
            let prefix = expiries.pop().expect("valid prefix expiry is retained");
            assert_eq!(
                prefix.expiry(),
                CertificateExpiryValue::Known(
                    parse_utc(PREFIX_TIMESTAMP).expect("valid prefix timestamp")
                )
            );
            assert_eq!(certificate.expiry(), expected);
            Some(certificate)
        }
        (
            Err(CertificateEvidenceError::InvalidTimestamp),
            Err(CertificateBatchError::Invalid {
                index: 1,
                source: CertificateEvidenceError::InvalidTimestamp,
            }),
        ) => None,
        (expected, actual) => panic!("expiry collection disagrees: {expected:?} / {actual:?}"),
    }
}

fn assert_seeded_health_timestamps(certificate: &CertificateExpiry) {
    const GMT_ONE: &str = "Fri, 3 Jun 2022 05:01:10 GMT";
    const GMT_TWO: &str = "Fri, 03 Jun 2022 05:01:11 GMT";
    const GMT_REPORTED: &str = "Thu, 27 Aug 2026 13:19:03 GMT";
    const ISO: &str = "2022-06-03T07:01:10.125+02:00";
    const BASE: i64 = 1_654_232_470_000;
    let invalid_start = Err(HealthEvidenceError::InvalidTimestamp(TimestampField::Start));
    let invalid_end = Err(HealthEvidenceError::InvalidTimestamp(TimestampField::End));

    for (start, end, expected) in [
        (GMT_ONE, ISO, Ok((BASE, BASE + 125))),
        (ISO, "Fri, 31 Jun 2022 05:01:11 GMT", invalid_end),
        ("Fri, 0 Jun 2022 05:01:10 GMT", ISO, invalid_start),
        (ISO, "Thu, 3 Jun 2022 05:01:11 GMT", invalid_end),
        ("Thu, 03 Jun 2022 05:01:11 GMT", GMT_TWO, invalid_start),
        (GMT_ONE, "2022-06-31T05:01:11Z", invalid_end),
        ("2022-06-31T05:01:11Z", GMT_TWO, invalid_start),
        (GMT_TWO, GMT_ONE, Err(HealthEvidenceError::ReversedInterval)),
        (ISO, GMT_TWO, Ok((BASE + 125, BASE + 1_000))),
        (
            GMT_TWO,
            "Fri, 3 Jun 2022 05:01:11 GMT",
            Ok((BASE + 1_000, BASE + 1_000)),
        ),
        (
            GMT_REPORTED,
            GMT_REPORTED,
            Ok((1_787_836_743_000, 1_787_836_743_000)),
        ),
    ] {
        assert_eq!(
            expected_health_interval(start, end),
            expected,
            "{start:?} / {end:?}"
        );
        if let Some(event) = assert_scheduled_change(start, end, expected) {
            assert_calendar_projection(certificate, &event);
        }
    }
}

fn expected_gmt(value: &str) -> Option<OffsetDateTime> {
    let (weekday, rest) = value.split_once(", ")?;
    let (date, clock) = rest.rsplit_once(' ')?;
    let (day, rest) = date.split_once(' ')?;
    let (month, year) = rest.split_once(' ')?;
    if !matches!(day.len(), 1 | 2) || year.len() != 4 {
        return None;
    }
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|&abbreviation| abbreviation == month)?;
    let month = Month::try_from(u8::try_from(month + 1).ok()?).ok()?;
    let date = Date::from_calendar_date(decimal(year)?, month, decimal(day)?).ok()?;
    let weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    if weekdays.get(usize::from(date.weekday().number_days_from_monday())) != Some(&weekday) {
        return None;
    }

    let (hour, rest) = clock.split_once(':')?;
    let (minute, second) = rest.split_once(':')?;
    if [hour, minute, second].iter().any(|part| part.len() != 2) {
        return None;
    }
    let time = Time::from_hms(decimal(hour)?, decimal(minute)?, decimal(second)?).ok()?;
    Some(date.with_time(time).assume_utc())
}

fn decimal<T: std::str::FromStr>(value: &str) -> Option<T> {
    if !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn expected_rfc3339(value: &str) -> Option<OffsetDateTime> {
    let bytes = value.as_bytes();
    if !matches!(bytes.get(10).copied(), Some(b'T' | b't')) || bytes.get(17..19) == Some(b"60") {
        return None;
    }
    let instant = OffsetDateTime::parse(value, &Rfc3339).ok()?;
    if let Some(fraction) = value.get(19..).and_then(|suffix| suffix.strip_prefix('.'))
        && fraction
            .bytes()
            .take_while(u8::is_ascii_digit)
            .skip(3)
            .any(|digit| digit != b'0')
    {
        return None;
    }
    Some(instant)
}

fn expected_health_millis(value: &str) -> Option<i64> {
    if value.len() > 256 {
        return None;
    }
    let instant = match value.strip_suffix(" GMT") {
        Some(gmt) => expected_gmt(gmt)?,
        None => expected_rfc3339(value)?,
    };
    let millis = instant
        .unix_timestamp()
        .checked_mul(1_000)?
        .checked_add(i64::from(instant.millisecond()))?;
    (millis >= 0).then_some(millis)
}

fn expected_health_interval(start: &str, end: &str) -> Result<(i64, i64), HealthEvidenceError> {
    let start = expected_health_millis(start)
        .ok_or(HealthEvidenceError::InvalidTimestamp(TimestampField::Start))?;
    let end = expected_health_millis(end)
        .ok_or(HealthEvidenceError::InvalidTimestamp(TimestampField::End))?;
    if end < start {
        return Err(HealthEvidenceError::ReversedInterval);
    }
    Ok((start, end))
}

fn assert_scheduled_change(
    start: &str,
    end: &str,
    expected: Result<(i64, i64), HealthEvidenceError>,
) -> Option<ScheduledChange> {
    let change = scheduled_record(WITNESS_EVENT_ARN, start, Some(end))
        .and_then(parse_health_change)
        .map(|event| event.expect("scheduled event is retained"));
    assert_eq!(
        change
            .as_ref()
            .map(|event| (event.start().value(), event.end().map(EpochMillis::value))),
        expected.as_ref().map(|&(start, end)| (start, Some(end))),
        "{start:?} / {end:?}"
    );
    if let Ok(event) = &change {
        assert_eq!(event.event_arn(), WITNESS_EVENT_ARN);
        assert_eq!(event.region().as_str(), "us-east-1");
        assert_eq!(event.affected_resources(), None);
        assert_eq!(event.source_id(), "health:record");
        assert_eq!(event.category(), HealthEventCategory::ScheduledChange);
        assert_eq!(event.status(), HealthEventStatus::Scheduled);
    }
    change.ok()
}

fn assert_calendar_conserves_inputs(
    certificate: &CertificateExpiry,
    event: &ScheduledChange,
    expected_health_date: Option<Date>,
    expected_certificate_date: Option<Date>,
    calendar: &inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_>,
) {
    let expected_certificate_instant = match certificate.expiry() {
        CertificateExpiryValue::Known(instant) => Some(instant),
        CertificateExpiryValue::Unknown => None,
    };
    assert!(calendar.rejected().is_empty());
    assert_eq!(calendar.dated().len() + calendar.undated().len(), 3);

    let expected_health_kind = CalendarSignalKind::HealthChange {
        category: event.category(),
        status: event.status(),
        delivery: event.delivery(),
    };
    let mut dated_health = 0;
    let mut dated_certificate = 0;
    for entry in calendar.dated() {
        match (&entry.kind, &entry.target) {
            (
                CalendarSignalKind::HealthChange { .. },
                CalendarTarget::HealthChange {
                    event_arn,
                    region,
                    resources,
                },
            ) => {
                assert_eq!(Some(entry.date), expected_health_date);
                assert_eq!(entry.kind, expected_health_kind);
                assert_eq!(entry.source_id, event.source_id());
                assert_eq!(*event_arn, event.event_arn());
                assert_eq!(*region, event.region());
                assert_eq!(*resources, event.affected_resources());
                assert_eq!(entry.instant, Some(event.start()));
                assert_eq!(entry.end_instant, event.end());
                dated_health += 1;
            }
            (
                CalendarSignalKind::CertificateExpiry,
                CalendarTarget::Certificate(certificate_id),
            ) => {
                assert_eq!(Some(entry.date), expected_certificate_date);
                assert_eq!(entry.source_id, certificate.source().as_str());
                assert_eq!(*certificate_id, certificate.certificate_id());
                assert_eq!(entry.instant, expected_certificate_instant);
                assert_eq!(entry.end_instant, None);
                dated_certificate += 1;
            }
            _ => panic!("dated calendar entry does not conserve an input signal"),
        }
    }

    let mut undated_health = 0;
    let mut undated_certificate = 0;
    let mut undated_unknown = 0;
    for signal in calendar.undated() {
        match (&signal.kind, &signal.target) {
            (
                CalendarSignalKind::HealthChange { .. },
                CalendarTarget::HealthChange {
                    event_arn,
                    region,
                    resources,
                },
            ) => {
                assert!(expected_health_date.is_none());
                assert_eq!(signal.kind, expected_health_kind);
                assert_eq!(signal.source_id, event.source_id());
                assert_eq!(*event_arn, event.event_arn());
                assert_eq!(*region, event.region());
                assert_eq!(*resources, event.affected_resources());
                assert_eq!(signal.instant, Some(event.start()));
                assert_eq!(signal.end_instant, event.end());
                assert_eq!(signal.cause, UndatedCause::UnrepresentableInstant);
                undated_health += 1;
            }
            (
                CalendarSignalKind::CertificateExpiry,
                CalendarTarget::Certificate(certificate_id),
            ) => {
                assert!(expected_certificate_date.is_none());
                assert_eq!(signal.source_id, certificate.source().as_str());
                assert_eq!(*certificate_id, certificate.certificate_id());
                assert_eq!(signal.instant, expected_certificate_instant);
                assert_eq!(signal.end_instant, None);
                let cause = match expected_certificate_instant {
                    Some(_) => UndatedCause::UnrepresentableInstant,
                    None => UndatedCause::UnknownExpiry,
                };
                assert_eq!(signal.cause, cause);
                undated_certificate += 1;
            }
            (
                CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
                CalendarTarget::UnknownLifecycle(None),
            ) => {
                assert_eq!(signal.source_id, "lifecycle:unknown");
                assert_eq!(signal.instant, None);
                assert_eq!(signal.end_instant, None);
                assert_eq!(signal.cause, UndatedCause::UnknownDate);
                undated_unknown += 1;
            }
            _ => panic!("undated calendar entry does not conserve an input signal"),
        }
    }

    let expected_health_dated_count = usize::from(expected_health_date.is_some());
    let expected_certificate_dated_count = usize::from(expected_certificate_date.is_some());
    assert_eq!(dated_health, expected_health_dated_count);
    assert_eq!(dated_certificate, expected_certificate_dated_count);
    assert_eq!(undated_health, 1 - expected_health_dated_count);
    assert_eq!(undated_certificate, 1 - expected_certificate_dated_count);
    assert_eq!(undated_unknown, 1);
}

fn expected_calendar_date(epoch_millis: i64) -> Option<Date> {
    OffsetDateTime::from_unix_timestamp(epoch_millis.div_euclid(1_000))
        .ok()
        .map(|instant| instant.date())
}

fn assert_calendar_projection(certificate: &CertificateExpiry, event: &ScheduledChange) {
    let lifecycle = [LifecycleSignal::Unknown {
        source_id: "lifecycle:unknown",
        kind: MilestoneKind::Block,
        date: None,
        target: None,
    }];
    let expected_health_date = expected_calendar_date(event.start().value());
    let expected_certificate_date = match certificate.expiry() {
        CertificateExpiryValue::Known(instant) => expected_calendar_date(instant.value()),
        CertificateExpiryValue::Unknown => None,
    };
    let calendar = build_calendar_entries(
        std::slice::from_ref(event),
        &lifecycle,
        std::slice::from_ref(certificate),
        &[],
    )
    .unwrap_or_else(|error| panic!("calendar construction failed: {error}"));
    assert_calendar_conserves_inputs(
        certificate,
        event,
        expected_health_date,
        expected_certificate_date,
        &calendar,
    );
}

fn exercise_input(data: &[u8]) -> Option<CertificateExpiryValue> {
    let (presence, input) = data.split_first()?;
    let expiry_present = presence & 1 != 0;
    let (expiry_bytes, remainder) = input.split_at(input.len() / 3);
    let (start_bytes, end_bytes) = remainder.split_at(remainder.len() / 2);
    let expiry_input = std::str::from_utf8(expiry_bytes).ok()?;
    let start_input = std::str::from_utf8(start_bytes).ok()?;
    let end_input = std::str::from_utf8(end_bytes).ok()?;

    let parsed_expiry = parse_fuzz_expiry(expiry_input, expiry_present);

    let parsed_change = assert_scheduled_change(
        start_input,
        end_input,
        expected_health_interval(start_input, end_input),
    );
    let (certificate, event) = parsed_expiry.zip(parsed_change)?;
    assert_calendar_projection(&certificate, &event);
    Some(certificate.expiry())
}

fuzz_target!(|data: &[u8]| {
    DETERMINISTIC_WITNESSES.get_or_init(assert_deterministic_witnesses);
    if data.len() <= 772 {
        let _ = exercise_input(data);
    }
});
