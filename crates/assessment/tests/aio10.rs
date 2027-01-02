#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::ops::{
    calendar::{self, MilestoneKind},
    certificate_expiry::{self, CertificateBatchError, parse_certificate_expiries},
    instant,
    maintenance_calendar::{
        CalendarBuild, CalendarBuildError, CalendarSignalKind, CalendarTarget, LifecycleSignal,
        MAX_CALENDAR_ENTRIES, RejectedCause, UndatedCause, build_calendar_entries,
    },
};
use inventory_core::inventory::EpochMillis;

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

#[path = "aio10/calendar_consumer.rs"]
mod calendar_consumer;

fn evidence(not_after: Option<&str>) -> certificate_expiry::CertificateEvidence {
    evidence_with_identity(
        String::from("cert-1"),
        not_after.map(String::from),
        String::from("acm:certificate:cert-1"),
    )
}

fn evidence_with_identity(
    certificate_id: String,
    not_after: Option<String>,
    source: String,
) -> certificate_expiry::CertificateEvidence {
    certificate_expiry::CertificateEvidence {
        certificate_id,
        not_after,
        source: certificate_expiry::CertificateExpirySource::new(source)
            .expect("valid certificate source"),
    }
}

#[test]
fn valid_certificate_expiry_preserves_identity_source_and_millisecond_instant() {
    let expiry =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("valid certificate expiry");

    assert_eq!(expiry.certificate_id(), "cert-1");
    assert_eq!(
        expiry.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(
            EpochMillis::new(1_933_156_800_125).expect("valid epoch")
        )
    );
    assert_eq!(expiry.source().as_str(), "acm:certificate:cert-1");
}

#[test]
fn repeated_certificate_parse_returns_the_same_observable_result() {
    let first =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("first parse");
    let second =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("repeat parse");
    let equivalent_offset = certificate_expiry::parse_certificate_expiry(evidence(Some(
        "2031-04-05T13:30:00.125+01:30",
    )))
    .expect("equivalent offset expiry");
    let distinct =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.126Z")))
            .expect("distinct expiry");

    assert_eq!(first, second);
    assert_eq!(first, equivalent_offset);
    assert_eq!(
        equivalent_offset.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(
            EpochMillis::new(1_933_156_800_125).expect("equivalent epoch")
        )
    );
    assert_eq!(
        distinct.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(
            EpochMillis::new(1_933_156_800_126).expect("valid epoch")
        )
    );
}

#[test]
fn invalid_timestamp_after_success_is_rejected_without_reusing_expiry() {
    let valid =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("valid expiry");
    assert_eq!(
        valid.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(
            EpochMillis::new(1_933_156_800_125).expect("valid epoch")
        )
    );

    for invalid in [
        "",
        "2031-02-30T00:00:00Z",
        "2031-04-05T12:00:00.1250000001Z",
    ] {
        assert_eq!(
            certificate_expiry::parse_certificate_expiry(evidence(Some(invalid))),
            Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
        );
    }

    let adjacent_nine_digit_fraction = certificate_expiry::parse_certificate_expiry(evidence(
        Some("2031-04-05T12:00:00.125000000Z"),
    ))
    .expect("nine fractional digits with only millisecond precision");
    assert_eq!(
        adjacent_nine_digit_fraction.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(
            EpochMillis::new(1_933_156_800_125).expect("valid epoch")
        )
    );
}

#[test]
fn certificate_rejects_real_leap_second_and_recovers_with_adjacent_valid_timestamp() {
    assert_eq!(
        certificate_expiry::parse_certificate_expiry(evidence(Some("2016-12-31T23:59:60Z"))),
        Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
    );

    let recovered =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2016-12-31T23:59:59.999Z")))
            .expect("valid timestamp immediately before the real leap second");
    assert_eq!(
        recovered.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(
            EpochMillis::new(1_483_228_799_999).expect("valid epoch")
        )
    );
}

fn assert_certificate_expiry_calendar(
    calendar: &CalendarBuild<'_>,
    expected: &[(&str, &str, i32, time::Month, u8, i64)],
) {
    assert_eq!(calendar.dated().len(), expected.len());
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    for (entry, (source_id, certificate_id, year, month, day, instant)) in
        calendar.dated().iter().zip(expected)
    {
        assert_eq!(entry.source_id, *source_id);
        assert_eq!(entry.date.to_calendar_date(), (*year, *month, *day));
        assert_eq!(entry.instant.map(EpochMillis::value), Some(*instant));
        assert_eq!(entry.end_instant, None);
        assert_eq!(entry.kind, CalendarSignalKind::CertificateExpiry);
        assert_eq!(entry.target, CalendarTarget::Certificate(certificate_id));
    }
}

fn parse_and_replace_certificate_batch<'a>(
    calendar: &mut CalendarBuild<'a>,
    expiries: &'a mut Vec<certificate_expiry::CertificateExpiry>,
    evidence: Vec<certificate_expiry::CertificateEvidence>,
) -> Result<(), CertificateBatchError> {
    *expiries = parse_certificate_expiries(evidence)?;
    assert_eq!(
        calendar.replace(&[], &[], expiries, &[]),
        Ok(()),
        "certificate-only replacement fits the calendar limit"
    );
    Ok(())
}

#[test]
fn valid_then_malformed_batch_preserves_calendar_publication_and_recovers() {
    let signed_offset_batch = || {
        vec![
            evidence_with_identity(
                String::from("cert-positive-offset"),
                Some(String::from("2031-04-05T00:30:00+01:00")),
                String::from("acm:certificate:positive-offset"),
            ),
            evidence_with_identity(
                String::from("cert-negative-offset"),
                Some(String::from("2031-04-05T00:00:00-01:00")),
                String::from("acm:certificate:negative-offset"),
            ),
        ]
    };
    let expected_signed_offset_rows = [
        (
            "acm:certificate:positive-offset",
            "cert-positive-offset",
            2031,
            time::Month::April,
            4,
            1_933_111_800_000,
        ),
        (
            "acm:certificate:negative-offset",
            "cert-negative-offset",
            2031,
            time::Month::April,
            5,
            1_933_117_200_000,
        ),
    ];

    let mut original = Vec::new();
    let mut rejected = Vec::new();
    let mut recovered = Vec::new();
    let mut published = CalendarBuild::default();
    parse_and_replace_certificate_batch(&mut published, &mut original, signed_offset_batch())
        .expect("publish original batch");
    assert_certificate_expiry_calendar(&published, &expected_signed_offset_rows);
    let original_dated = published.dated().to_vec();
    let original_undated = published.undated().to_vec();
    let original_rejected = published.rejected().to_vec();

    let mut row_zero_rejected = Vec::new();
    assert_eq!(
        parse_and_replace_certificate_batch(
            &mut published,
            &mut row_zero_rejected,
            vec![evidence_with_identity(
                String::from("cert-invalid-first"),
                Some(String::from("2031-02-30T00:00:00Z")),
                String::from("acm:certificate:invalid-first"),
            )],
        ),
        Err(CertificateBatchError::Invalid {
            index: 0,
            source: certificate_expiry::CertificateEvidenceError::InvalidTimestamp,
        })
    );
    assert_eq!(published.dated(), original_dated.as_slice());
    assert_eq!(published.undated(), original_undated.as_slice());
    assert_eq!(published.rejected(), original_rejected.as_slice());

    let mut malformed_later_row = vec![
        evidence_with_identity(
            String::from("cert-positive-offset"),
            Some(String::from("2031-04-06T00:30:00+01:00")),
            String::from("acm:certificate:positive-offset"),
        ),
        evidence_with_identity(
            String::from("cert-negative-offset"),
            Some(String::from("2031-04-06T00:00:00-01:00")),
            String::from("acm:certificate:negative-offset"),
        ),
    ];
    malformed_later_row.push(evidence_with_identity(
        String::from("cert-invalid"),
        Some(String::from("2031-02-30T00:00:00Z")),
        String::from("acm:certificate:invalid"),
    ));
    assert_eq!(
        parse_and_replace_certificate_batch(&mut published, &mut rejected, malformed_later_row),
        Err(CertificateBatchError::Invalid {
            index: 2,
            source: certificate_expiry::CertificateEvidenceError::InvalidTimestamp,
        })
    );
    assert_eq!(published.dated(), original_dated.as_slice());
    assert_eq!(published.undated(), original_undated.as_slice());
    assert_eq!(published.rejected(), original_rejected.as_slice());

    let recovery = vec![evidence_with_identity(
        String::from("cert-recovered"),
        Some(String::from("2031-04-07T12:00:00.125Z")),
        String::from("acm:certificate:recovered"),
    )];
    parse_and_replace_certificate_batch(&mut published, &mut recovered, recovery)
        .expect("publish fresh recovery batch");
    let expected_recovery_rows = [(
        "acm:certificate:recovered",
        "cert-recovered",
        2031,
        time::Month::April,
        7,
        1_933_329_600_125,
    )];
    assert_certificate_expiry_calendar(&published, &expected_recovery_rows);
    assert_ne!(published.dated(), original_dated.as_slice());

    let mut reversed = signed_offset_batch();
    reversed.reverse();
    let parsed_reversed = parse_certificate_expiries(reversed).expect("valid reversed batch");
    let reversed_calendar =
        build_calendar_entries(&[], &[], &parsed_reversed, &[]).expect("publish reversed batch");
    assert_eq!(reversed_calendar.dated(), original_dated.as_slice());
    assert_eq!(reversed_calendar.undated(), original_undated.as_slice());
    assert_eq!(reversed_calendar.rejected(), original_rejected.as_slice());
    assert!(row_zero_rejected.is_empty());
}

#[test]
fn mixed_certificate_batch_rejection_preserves_every_projection_and_recovers() {
    let lifecycle = [LifecycleSignal::Unknown {
        source_id: "",
        kind: MilestoneKind::Block,
        date: Some(calendar::parse_date("1970-01-01").expect("valid lifecycle date")),
        target: Some("runtime:rejected"),
    }];
    let initial = vec![evidence(Some("1970-01-01T00:00:00Z")), evidence(None)];
    let initial_expiries = parse_certificate_expiries(initial).expect("valid mixed observations");
    let mut published = CalendarBuild::default();
    published
        .replace(&[], &lifecycle, &initial_expiries, &[])
        .expect("publish mixed certificate and rejected lifecycle observations");

    assert_eq!(published.dated().len(), 1);
    let [known] = published.dated() else {
        panic!("expected the known Unix-epoch certificate expiry");
    };
    assert_eq!(known.source_id, "acm:certificate:cert-1");
    assert_eq!(known.target, CalendarTarget::Certificate("cert-1"));
    assert_eq!(known.kind, CalendarSignalKind::CertificateExpiry);
    assert_eq!(
        known.date.to_calendar_date(),
        (1970, time::Month::January, 1)
    );
    assert_eq!(known.instant.map(EpochMillis::value), Some(0));
    assert_eq!(known.end_instant, None);

    assert_eq!(published.undated().len(), 1);
    let [unknown] = published.undated() else {
        panic!("expected the absent certificate expiry to remain undated");
    };
    assert_eq!(unknown.source_id, "acm:certificate:cert-1");
    assert_eq!(unknown.target, CalendarTarget::Certificate("cert-1"));
    assert_eq!(unknown.kind, CalendarSignalKind::CertificateExpiry);
    assert_eq!(unknown.cause, UndatedCause::UnknownExpiry);
    assert_eq!(unknown.instant, None);
    assert_eq!(unknown.end_instant, None);

    assert_eq!(published.rejected().len(), 1);
    let [rejected] = published.rejected() else {
        panic!("expected the missing lifecycle source to remain rejected");
    };
    assert_eq!(rejected.source_id, "");
    assert_eq!(
        rejected.kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(rejected.cause, RejectedCause::MissingSourceId);
    assert_eq!(
        rejected.target,
        CalendarTarget::UnknownLifecycle(Some("runtime:rejected"))
    );

    let original_dated = published.dated().to_vec();
    let original_undated = published.undated().to_vec();
    let original_rejected = published.rejected().to_vec();
    let malformed = vec![
        evidence_with_identity(
            String::from("cert-staged-known"),
            Some(String::from("2031-04-06T12:00:00Z")),
            String::from("acm:certificate:staged-known"),
        ),
        evidence_with_identity(
            String::from("cert-staged-unknown"),
            None,
            String::from("acm:certificate:staged-unknown"),
        ),
        evidence_with_identity(
            String::from("cert-empty-timestamp"),
            Some(String::new()),
            String::from("acm:certificate:empty-timestamp"),
        ),
        evidence_with_identity(
            String::from("cert-invalid-date"),
            Some(String::from("2031-02-30T00:00:00Z")),
            String::from("acm:certificate:invalid-date"),
        ),
    ];
    let mut rejected_expiries = Vec::new();
    assert_eq!(
        parse_and_replace_certificate_batch(&mut published, &mut rejected_expiries, malformed),
        Err(CertificateBatchError::Invalid {
            index: 2,
            source: certificate_expiry::CertificateEvidenceError::InvalidTimestamp,
        })
    );
    assert_eq!(published.dated(), original_dated.as_slice());
    assert_eq!(published.undated(), original_undated.as_slice());
    assert_eq!(published.rejected(), original_rejected.as_slice());

    let mut recovered_expiries = Vec::new();
    parse_and_replace_certificate_batch(
        &mut published,
        &mut recovered_expiries,
        vec![evidence_with_identity(
            String::from("cert-recovered"),
            Some(String::from("1970-01-02T00:00:00Z")),
            String::from("acm:certificate:recovered"),
        )],
    )
    .expect("publish fresh valid recovery");
    assert_eq!(published.dated().len(), 1);
    assert_eq!(published.dated()[0].source_id, "acm:certificate:recovered");
    assert_eq!(
        published.dated()[0].target,
        CalendarTarget::Certificate("cert-recovered")
    );
    assert_eq!(
        published.dated()[0].date.to_calendar_date(),
        (1970, time::Month::January, 2)
    );
    assert_eq!(
        published.dated()[0].instant.map(EpochMillis::value),
        Some(86_400_000)
    );
    assert!(published.undated().is_empty());
    assert!(published.rejected().is_empty());
    assert!(rejected_expiries.is_empty());
}

#[test]
fn repeated_certificate_preserves_unknown_and_restored_observations() {
    use inventory_assessment::ops::maintenance_calendar::UndatedCause;

    let rows = [
        ("acm:first", Some("2031-04-05T00:00:00Z")),
        ("acm:missing", None),
        ("acm:restored", Some("2031-04-06T00:00:00Z")),
    ];
    let batch = rows
        .into_iter()
        .map(|(source, instant)| {
            evidence_with_identity(
                "cert-1".to_owned(),
                instant.map(str::to_owned),
                source.to_owned(),
            )
        })
        .collect();
    let parsed = parse_certificate_expiries(batch).expect("valid mixed batch");
    let calendar = build_calendar_entries(&[], &[], &parsed, &[]).expect("mixed calendar");
    assert!(calendar.rejected().is_empty());
    assert_eq!(calendar.dated().len(), 2);
    for (entry, (source, day, instant)) in calendar.dated().iter().zip([
        ("acm:first", 5, 1_933_113_600_000),
        ("acm:restored", 6, 1_933_200_000_000),
    ]) {
        assert_eq!(entry.source_id, source);
        assert_eq!(entry.target, CalendarTarget::Certificate("cert-1"));
        assert_eq!(
            entry.date.to_calendar_date(),
            (2031, time::Month::April, day)
        );
        assert_eq!(entry.instant.map(EpochMillis::value), Some(instant));
    }
    let [missing] = calendar.undated() else {
        panic!("only the middle observation lacks an expiry");
    };
    assert_eq!(missing.source_id, "acm:missing");
    assert_eq!(missing.target, CalendarTarget::Certificate("cert-1"));
    assert_eq!(missing.cause, UndatedCause::UnknownExpiry);
    assert_eq!(missing.instant, None);
    assert_eq!(missing.end_instant, None);

    let mut reversed_rows = rows;
    reversed_rows.reverse();
    let reversed_batch = reversed_rows
        .into_iter()
        .map(|(source, instant)| {
            evidence_with_identity(
                "cert-1".to_owned(),
                instant.map(str::to_owned),
                source.to_owned(),
            )
        })
        .collect();
    let reversed_parsed =
        parse_certificate_expiries(reversed_batch).expect("valid reversed mixed batch");
    let reversed_calendar =
        build_calendar_entries(&[], &[], &reversed_parsed, &[]).expect("replayed mixed calendar");
    assert_eq!(reversed_calendar, calendar);
}

#[test]
fn certificate_batch_enforces_the_row_limit_before_parsing() {
    assert_eq!(parse_certificate_expiries(Vec::new()), Ok(Vec::new()));

    let maximum = (0..4096).map(|_| evidence(None)).collect();
    let expiries = parse_certificate_expiries(maximum).expect("batch at the row limit");
    assert_eq!(expiries.len(), 4096);
    assert!(
        expiries.iter().all(|expiry| {
            expiry.expiry() == certificate_expiry::CertificateExpiryValue::Unknown
        })
    );

    let oversized = (0..4097)
        .map(|index| evidence((index == 0).then_some("malformed")))
        .collect();
    assert_eq!(
        parse_certificate_expiries(oversized),
        Err(CertificateBatchError::TooMany)
    );
}

#[test]
fn mixed_certificate_and_lifecycle_calendar_enforces_exact_entry_limit_and_recovers() {
    let evidence = (0..MAX_CALENDAR_ENTRIES)
        .map(|index| {
            evidence_with_identity(
                format!("cert-{index:04}"),
                (index == 0).then(|| String::from("2031-04-05T12:00:00.125Z")),
                format!("acm:certificate:{index:04}"),
            )
        })
        .collect();
    let expiries = parse_certificate_expiries(evidence).expect("exact-bound certificate batch");
    let accepted = build_calendar_entries(&[], &[], &expiries, &[])
        .expect("exact-bound certificate projection");

    assert_eq!(expiries.len(), MAX_CALENDAR_ENTRIES);
    assert_eq!(accepted.dated().len(), 1);
    assert_eq!(accepted.undated().len(), MAX_CALENDAR_ENTRIES - 1);
    assert!(accepted.rejected().is_empty());
    let [known] = accepted.dated() else {
        panic!("expected the one known certificate expiry");
    };
    assert_eq!(known.source_id, "acm:certificate:0000");
    assert_eq!(known.target, CalendarTarget::Certificate("cert-0000"));
    assert_eq!(known.kind, CalendarSignalKind::CertificateExpiry);
    assert_eq!(known.date.to_calendar_date(), (2031, time::Month::April, 5));
    assert_eq!(
        known.instant.map(EpochMillis::value),
        Some(1_933_156_800_125)
    );
    assert_eq!(known.end_instant, None);
    for (index, (expiry, signal)) in expiries
        .iter()
        .skip(1)
        .zip(accepted.undated().iter())
        .enumerate()
    {
        let certificate_id = format!("cert-{:04}", index + 1);
        let source_id = format!("acm:certificate:{:04}", index + 1);
        assert_eq!(expiry.certificate_id(), certificate_id);
        assert_eq!(expiry.source().as_str(), source_id);
        assert_eq!(
            expiry.expiry(),
            certificate_expiry::CertificateExpiryValue::Unknown
        );
        assert_eq!(signal.source_id, source_id);
        assert_eq!(signal.target, CalendarTarget::Certificate(&certificate_id));
        assert_eq!(signal.kind, CalendarSignalKind::CertificateExpiry);
        assert_eq!(signal.cause, UndatedCause::UnknownExpiry);
        assert_eq!(signal.instant, None);
        assert_eq!(signal.end_instant, None);
    }

    let lifecycle = [
        LifecycleSignal::Unknown {
            source_id: "lifecycle:additional",
            kind: MilestoneKind::Block,
            date: Some(calendar::parse_date("2031-04-06").expect("valid lifecycle date")),
            target: Some("runtime:additional"),
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("runtime:rejected"),
        },
    ];
    let exact_evidence = (0..MAX_CALENDAR_ENTRIES - 2)
        .map(|index| {
            evidence_with_identity(
                format!("mixed-cert-{index:04}"),
                (index == 0).then(|| String::from("2031-04-05T12:00:00.125Z")),
                format!("acm:mixed-certificate:{index:04}"),
            )
        })
        .collect();
    let exact_expiries =
        parse_certificate_expiries(exact_evidence).expect("4095 certificate observations");
    let mut current = CalendarBuild::default();
    current
        .replace(&[], &lifecycle, &exact_expiries, &[])
        .expect("4094 certificates, one dated lifecycle entry, and one rejection");
    assert_eq!(current.dated().len(), 2);
    assert_eq!(current.undated().len(), MAX_CALENDAR_ENTRIES - 3);
    assert_eq!(current.rejected().len(), 1);
    assert_eq!(
        current
            .dated()
            .first()
            .expect("first certificate is dated")
            .source_id,
        "acm:mixed-certificate:0000"
    );
    let lifecycle_entry = current
        .dated()
        .iter()
        .find(|entry| entry.source_id == "lifecycle:additional")
        .expect("additional lifecycle entry is published");
    assert_eq!(
        lifecycle_entry.kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        lifecycle_entry.target,
        CalendarTarget::UnknownLifecycle(Some("runtime:additional"))
    );
    assert_eq!(
        lifecycle_entry.date.to_calendar_date(),
        (2031, time::Month::April, 6)
    );
    let [rejected_entry] = current.rejected() else {
        panic!("expected the missing lifecycle source to be rejected");
    };
    assert_eq!(rejected_entry.source_id, "");
    assert_eq!(
        rejected_entry.kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(rejected_entry.cause, RejectedCause::MissingSourceId);
    assert_eq!(
        rejected_entry.target,
        CalendarTarget::UnknownLifecycle(Some("runtime:rejected"))
    );
    let previous_dated = current.dated().to_vec();
    let previous_undated = current.undated().to_vec();
    let previous_rejected = current.rejected().to_vec();

    assert_eq!(
        current.replace(&[], &lifecycle, &expiries, &[]),
        Err(CalendarBuildError::EntryLimitExceeded {
            limit: MAX_CALENDAR_ENTRIES,
        })
    );
    assert_eq!(current.dated(), previous_dated.as_slice());
    assert_eq!(current.undated(), previous_undated.as_slice());
    assert_eq!(current.rejected(), previous_rejected.as_slice());

    let recovery_evidence = (0..MAX_CALENDAR_ENTRIES - 2)
        .map(|index| {
            evidence_with_identity(
                format!("recovered-cert-{index:04}"),
                (index < 2).then(|| format!("2031-04-{:02}T12:00:00.125Z", 7 + index)),
                format!("acm:recovered-certificate:{index:04}"),
            )
        })
        .collect();
    let recovery_expiries = parse_certificate_expiries(recovery_evidence)
        .expect("4095 certificate observations for recovery");
    current
        .replace(&[], &lifecycle, &recovery_expiries, &[])
        .expect("4094 certificates, one dated lifecycle entry, and one rejection fit");
    assert_eq!(recovery_expiries.len(), MAX_CALENDAR_ENTRIES - 2);
    assert_eq!(current.dated().len(), 3);
    assert_eq!(current.undated().len(), MAX_CALENDAR_ENTRIES - 4);
    assert_eq!(current.rejected().len(), 1);
    for (source_id, certificate_id, day, instant) in [
        (
            "acm:recovered-certificate:0000",
            "recovered-cert-0000",
            7,
            1_933_329_600_125,
        ),
        (
            "acm:recovered-certificate:0001",
            "recovered-cert-0001",
            8,
            1_933_416_000_125,
        ),
    ] {
        let entry = current
            .dated()
            .iter()
            .find(|entry| entry.source_id == source_id)
            .expect("recovered known expiry is published");
        assert_eq!(entry.target, CalendarTarget::Certificate(certificate_id));
        assert_eq!(entry.kind, CalendarSignalKind::CertificateExpiry);
        assert_eq!(
            entry.date.to_calendar_date(),
            (2031, time::Month::April, day)
        );
        assert_eq!(entry.instant.map(EpochMillis::value), Some(instant));
        assert_eq!(entry.end_instant, None);
    }
    for (index, entry) in current.undated().iter().enumerate() {
        let certificate_index = index + 2;
        let certificate_id = format!("recovered-cert-{certificate_index:04}");
        let source_id = format!("acm:recovered-certificate:{certificate_index:04}");
        assert_eq!(entry.source_id, source_id);
        assert_eq!(entry.target, CalendarTarget::Certificate(&certificate_id));
        assert_eq!(entry.kind, CalendarSignalKind::CertificateExpiry);
        assert_eq!(entry.cause, UndatedCause::UnknownExpiry);
        assert_eq!(entry.instant, None);
        assert_eq!(entry.end_instant, None);
    }
    let recovered_lifecycle = current
        .dated()
        .iter()
        .find(|entry| entry.source_id == "lifecycle:additional")
        .expect("lifecycle entry is retained in recovery");
    assert_eq!(
        recovered_lifecycle.kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        recovered_lifecycle.target,
        CalendarTarget::UnknownLifecycle(Some("runtime:additional"))
    );
    assert_eq!(
        recovered_lifecycle.date.to_calendar_date(),
        (2031, time::Month::April, 6)
    );
    let [recovered_rejection] = current.rejected() else {
        panic!("expected the missing lifecycle source to remain rejected");
    };
    assert_eq!(recovered_rejection.source_id, "");
    assert_eq!(
        recovered_rejection.kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(recovered_rejection.cause, RejectedCause::MissingSourceId);
    assert_eq!(
        recovered_rejection.target,
        CalendarTarget::UnknownLifecycle(Some("runtime:rejected"))
    );
    assert_ne!(current.dated(), previous_dated.as_slice());
}

#[test]
fn absent_certificate_expiry_remains_unknown() {
    let expiry = certificate_expiry::parse_certificate_expiry(evidence(None))
        .expect("missing expiry remains valid evidence");

    assert_eq!(
        expiry.expiry(),
        certificate_expiry::CertificateExpiryValue::Unknown
    );
    assert_eq!(expiry.certificate_id(), "cert-1");
}

#[test]
fn missing_certificate_identity_is_rejected() {
    let evidence = certificate_expiry::CertificateEvidence {
        certificate_id: String::new(),
        ..evidence(None)
    };

    assert_eq!(
        certificate_expiry::parse_certificate_expiry(evidence),
        Err(certificate_expiry::CertificateEvidenceError::EmptyIdentity)
    );
}

#[test]
fn missing_certificate_source_is_rejected() {
    assert_eq!(
        certificate_expiry::CertificateExpirySource::new(String::new()),
        Err(certificate_expiry::CertificateEvidenceError::EmptySource)
    );
}

#[test]
fn maximum_certificate_identity_and_source_lengths_are_accepted() {
    let maximum = String::from("é").repeat(2048);
    let expiry =
        certificate_expiry::parse_certificate_expiry(certificate_expiry::CertificateEvidence {
            certificate_id: maximum.clone(),
            not_after: None,
            source: certificate_expiry::CertificateExpirySource::new(maximum.clone())
                .expect("maximum source length"),
        })
        .expect("maximum identity and source lengths");
    assert_eq!(expiry.certificate_id(), maximum);
    assert_eq!(expiry.source().as_str(), maximum);
}

#[test]
fn certificate_identity_and_source_limits_are_enforced() {
    let oversized = String::from("x").repeat(4097);
    let oversized_multibyte = format!("{}x", String::from("é").repeat(2048));
    assert_eq!(oversized_multibyte.len(), 4097);
    assert_eq!(
        certificate_expiry::parse_certificate_expiry(certificate_expiry::CertificateEvidence {
            certificate_id: oversized_multibyte.clone(),
            not_after: None,
            source: certificate_expiry::CertificateExpirySource::new(String::from("source"))
                .expect("valid source"),
        }),
        Err(certificate_expiry::CertificateEvidenceError::IdentityTooLong)
    );
    assert_eq!(
        certificate_expiry::CertificateExpirySource::new(oversized_multibyte),
        Err(certificate_expiry::CertificateEvidenceError::SourceTooLong)
    );
    assert_eq!(
        certificate_expiry::parse_certificate_expiry(certificate_expiry::CertificateEvidence {
            certificate_id: oversized.clone(),
            not_after: None,
            source: certificate_expiry::CertificateExpirySource::new(String::from("source"))
                .expect("valid source"),
        }),
        Err(certificate_expiry::CertificateEvidenceError::IdentityTooLong)
    );
    assert_eq!(
        certificate_expiry::CertificateExpirySource::new(oversized.clone()),
        Err(certificate_expiry::CertificateEvidenceError::SourceTooLong)
    );
    assert_eq!(
        certificate_expiry::parse_certificate_expiry(certificate_expiry::CertificateEvidence {
            certificate_id: oversized,
            not_after: None,
            source: certificate_expiry::CertificateExpirySource::new(String::from("source"))
                .expect("valid source"),
        }),
        Err(certificate_expiry::CertificateEvidenceError::IdentityTooLong)
    );
}

#[test]
fn utc_parser_rejects_invalid_day_and_precision_below_millisecond() {
    assert_eq!(
        instant::parse_utc("2031-02-30T00:00:00Z"),
        Err(instant::InstantError::Invalid)
    );
    assert_eq!(
        instant::parse_utc("2031-04-05T12:00:00.1234Z"),
        Err(instant::InstantError::Precision)
    );
    assert_eq!(
        instant::parse_utc("2031-04-05T12:00:00.123Z").map(EpochMillis::value),
        Ok(1_933_156_800_123)
    );
    assert_eq!(
        instant::parse_utc("2031-04-05T12:00:00.123000Z").map(EpochMillis::value),
        Ok(1_933_156_800_123)
    );
}

#[test]
fn leap_day_offset_expiry_rejects_malformed_inputs_and_recovers_in_same_calendar() {
    let mut calendar = CalendarBuild::default();
    let mut expiries = Vec::new();
    let mut rejected_non_leap = Vec::new();
    let mut rejected_fraction = Vec::new();
    let mut recovered = Vec::new();

    parse_and_replace_certificate_batch(
        &mut calendar,
        &mut expiries,
        vec![evidence(Some("2000-03-01T00:30:00+01:00"))],
    )
    .expect("publish leap-day UTC offset expiry");
    let expected = [(
        "acm:certificate:cert-1",
        "cert-1",
        2000,
        time::Month::February,
        29,
        951_867_000_000,
    )];
    assert_certificate_expiry_calendar(&calendar, &expected);

    let original_dated = calendar.dated().to_vec();
    let original_undated = calendar.undated().to_vec();
    let original_rejected = calendar.rejected().to_vec();
    assert_eq!(
        parse_and_replace_certificate_batch(
            &mut calendar,
            &mut rejected_non_leap,
            vec![evidence(Some("2100-02-29T00:00:00Z"))],
        ),
        Err(CertificateBatchError::Invalid {
            index: 0,
            source: certificate_expiry::CertificateEvidenceError::InvalidTimestamp,
        })
    );
    assert_eq!(calendar.dated(), original_dated.as_slice());
    assert_eq!(calendar.undated(), original_undated.as_slice());
    assert_eq!(calendar.rejected(), original_rejected.as_slice());

    assert_eq!(
        parse_and_replace_certificate_batch(
            &mut calendar,
            &mut rejected_fraction,
            vec![evidence(Some("2000-02-29T23:30:00.0001Z"))],
        ),
        Err(CertificateBatchError::Invalid {
            index: 0,
            source: certificate_expiry::CertificateEvidenceError::InvalidTimestamp,
        })
    );
    assert_eq!(calendar.dated(), original_dated.as_slice());
    assert_eq!(calendar.undated(), original_undated.as_slice());
    assert_eq!(calendar.rejected(), original_rejected.as_slice());

    parse_and_replace_certificate_batch(
        &mut calendar,
        &mut recovered,
        vec![evidence(Some("2000-03-01T00:31:00+01:00"))],
    )
    .expect("same calendar consumer recovers after malformed timestamps");
    let expected_recovery = [(
        "acm:certificate:cert-1",
        "cert-1",
        2000,
        time::Month::February,
        29,
        951_867_060_000,
    )];
    assert_certificate_expiry_calendar(&calendar, &expected_recovery);
    assert_ne!(calendar.dated(), original_dated.as_slice());
    assert!(rejected_non_leap.is_empty());
    assert!(rejected_fraction.is_empty());
}

#[test]
fn certificate_timestamp_and_epoch_boundaries_preserve_public_behavior() {
    let maximum_timestamp = format!("1970-01-01T00:00:00.{}Z", "0".repeat(256 - 21));
    assert_eq!(maximum_timestamp.len(), 256);
    let maximum_expiry =
        certificate_expiry::parse_certificate_expiry(evidence(Some(&maximum_timestamp)))
            .expect("timestamp at the byte limit");
    assert_eq!(
        maximum_expiry.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(EpochMillis::new(0).expect("Unix epoch"))
    );
    let calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&maximum_expiry), &[])
        .expect("calendar accepts expiry at the byte limit");
    assert_eq!(calendar.dated().len(), 1);
    assert!(calendar.undated().is_empty());
    assert!(calendar.rejected().is_empty());
    let entry = calendar.dated().first().expect("dated epoch entry");
    assert_eq!(
        entry.date.to_calendar_date(),
        (1970, time::Month::January, 1)
    );
    assert_eq!(entry.instant.map(EpochMillis::value), Some(0));

    let oversized_timestamp = format!("1970-01-01T00:00:00.{}Z", "0".repeat(257 - 21));
    assert_eq!(oversized_timestamp.len(), 257);
    assert_eq!(
        instant::parse_utc(&oversized_timestamp),
        Err(instant::InstantError::TooLong)
    );
    assert_eq!(
        certificate_expiry::parse_certificate_expiry(evidence(Some(&oversized_timestamp))),
        Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
    );

    assert_eq!(
        instant::parse_utc("1969-12-31T23:59:59.999Z"),
        Err(instant::InstantError::BeforeEpoch)
    );
    assert_eq!(
        instant::parse_utc("1970-01-01T00:00:00Z").map(EpochMillis::value),
        Ok(0)
    );
    let upper_timestamp = "9999-12-31T23:59:59.999Z";
    let upper_expiry =
        certificate_expiry::parse_certificate_expiry(evidence(Some(upper_timestamp)))
            .expect("year 9999 upper inclusive expiry");
    assert_eq!(
        upper_expiry.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(
            EpochMillis::new(253_402_300_799_999).expect("year 9999 upper inclusive epoch")
        )
    );
    let upper_calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&upper_expiry), &[])
        .expect("calendar accepts year 9999 upper inclusive expiry");
    assert_eq!(upper_calendar.dated().len(), 1);
    assert!(upper_calendar.undated().is_empty());
    assert!(upper_calendar.rejected().is_empty());
    let upper_entry = upper_calendar
        .dated()
        .first()
        .expect("year 9999 dated entry");
    assert_eq!(
        upper_entry.date.to_calendar_date(),
        (9999, time::Month::December, 31)
    );
    assert_eq!(
        upper_entry.instant.map(EpochMillis::value),
        Some(253_402_300_799_999)
    );

    assert_eq!(
        certificate_expiry::parse_certificate_expiry(evidence(Some("1969-12-31T23:59:59.999Z",))),
        Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
    );
}

#[test]
fn offset_rollover_beyond_year_9999_is_known_but_undated_in_calendar() {
    let shifted_timestamp = "9999-12-31T23:00:00-01:00";
    let expiry = certificate_expiry::parse_certificate_expiry(evidence(Some(shifted_timestamp)))
        .expect("valid offset expiry normalizes beyond the calendar date range");
    let expected_instant = EpochMillis::new(253_402_300_800_000).expect("normalized expiry");
    assert_eq!(
        expiry.expiry(),
        certificate_expiry::CertificateExpiryValue::Known(expected_instant)
    );

    let duplicate = certificate_expiry::parse_certificate_expiry(evidence(Some(shifted_timestamp)))
        .expect("duplicate shifted expiry");
    let duplicate_expiries = [expiry, duplicate];
    let calendar = build_calendar_entries(&[], &[], &duplicate_expiries[..1], &[])
        .expect("calendar retains unrepresentable known expiry");
    let replay = build_calendar_entries(&[], &[], &duplicate_expiries[1..], &[])
        .expect("shifted expiry replay");
    assert_eq!(replay, calendar);
    assert!(calendar.dated().is_empty());
    assert_eq!(calendar.undated().len(), 1);
    assert!(calendar.rejected().is_empty());
    let signal = calendar
        .undated()
        .first()
        .expect("undated certificate expiry");
    assert_eq!(signal.source_id, "acm:certificate:cert-1");
    assert_eq!(signal.instant, Some(expected_instant));
    assert_eq!(
        signal.cause,
        inventory_assessment::ops::maintenance_calendar::UndatedCause::UnrepresentableInstant
    );
    assert_eq!(signal.kind, CalendarSignalKind::CertificateExpiry);
    assert_eq!(signal.target, CalendarTarget::Certificate("cert-1"));
    assert_eq!(signal.end_instant, None);

    let duplicate_calendar = build_calendar_entries(&[], &[], &duplicate_expiries, &[])
        .expect("calendar retains duplicate shifted expiries");
    assert!(duplicate_calendar.dated().is_empty());
    assert_eq!(duplicate_calendar.undated().len(), 2);
    assert!(duplicate_calendar.rejected().is_empty());
    assert_eq!(duplicate_calendar.undated()[0], calendar.undated()[0]);
    assert_eq!(duplicate_calendar.undated()[1], calendar.undated()[0]);

    let literal = "10000-01-01T00:00:00Z";
    assert_eq!(
        instant::parse_utc(literal),
        Err(instant::InstantError::Invalid)
    );
    let rejected = certificate_expiry::parse_certificate_expiry(evidence(Some(literal)));
    assert_eq!(
        rejected,
        Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
    );

    let recovered = certificate_expiry::parse_certificate_expiry(evidence(Some(shifted_timestamp)))
        .expect("shifted expiry recovers after invalid evidence");
    let recovered_calendar =
        build_calendar_entries(&[], &[], std::slice::from_ref(&recovered), &[])
            .expect("recovered calendar retains shifted expiry");
    assert_eq!(recovered_calendar, calendar);
}

#[test]
fn undated_shifted_certificate_ties_have_permutation_independent_order() {
    let expiry = |certificate_id: &str, source: &str, not_after: Option<&str>| {
        certificate_expiry::parse_certificate_expiry(evidence_with_identity(
            String::from(certificate_id),
            not_after.map(String::from),
            String::from(source),
        ))
        .expect("valid mixed certificate expiry")
    };
    let dated = expiry(
        "cert-dated",
        "acm:certificate:dated",
        Some("2031-04-05T12:00:00Z"),
    );
    let unknown = expiry("cert-z", "acm:certificate:shifted", None);
    let shifted_b = expiry(
        "cert-b",
        "acm:certificate:shifted",
        Some("9999-12-31T23:00:00-01:00"),
    );
    let shifted_a = expiry(
        "cert-a",
        "acm:certificate:shifted",
        Some("9999-12-31T23:30:00-01:00"),
    );
    let mut expiries = [dated, shifted_b, unknown, shifted_a];
    for _ in 0..2 {
        assert_shifted_calendar(&expiries);
        expiries.reverse();
    }
}

#[test]
fn same_target_shifted_undated_instants_sort_independently_and_recover() {
    let batch = |timestamps: [&str; 2]| {
        timestamps
            .into_iter()
            .map(|timestamp| {
                evidence_with_identity(
                    String::from("cert-a"),
                    Some(String::from(timestamp)),
                    String::from("acm:certificate:cert-a"),
                )
            })
            .collect()
    };
    let mut calendar = CalendarBuild::default();
    let mut original_expiries = Vec::new();
    let mut rejected_expiries = Vec::new();
    let mut recovery_expiries = Vec::new();

    parse_and_replace_certificate_batch(
        &mut calendar,
        &mut original_expiries,
        batch(["9999-12-31T22:00:00-02:01", "9999-12-31T21:30:00-03:00"]),
    )
    .expect("publish same-target shifted expiries");
    assert_same_target_shifted_calendar(&calendar, [253_402_300_860_000, 253_402_302_600_000]);

    let original_dated = calendar.dated().to_vec();
    let original_undated = calendar.undated().to_vec();
    let original_rejected = calendar.rejected().to_vec();
    assert_eq!(
        parse_and_replace_certificate_batch(
            &mut calendar,
            &mut rejected_expiries,
            vec![evidence_with_identity(
                String::from("cert-a"),
                Some(String::from("10000-01-01T00:00:00Z")),
                String::from("acm:certificate:cert-a"),
            )],
        ),
        Err(CertificateBatchError::Invalid {
            index: 0,
            source: certificate_expiry::CertificateEvidenceError::InvalidTimestamp,
        })
    );
    assert_eq!(calendar.dated(), original_dated.as_slice());
    assert_eq!(calendar.undated(), original_undated.as_slice());
    assert_eq!(calendar.rejected(), original_rejected.as_slice());

    parse_and_replace_certificate_batch(
        &mut calendar,
        &mut recovery_expiries,
        batch(["9999-12-31T22:30:00-02:01", "9999-12-31T22:00:00-03:00"]),
    )
    .expect("recover with distinct shifted expiries");
    assert_same_target_shifted_calendar(&calendar, [253_402_302_660_000, 253_402_304_400_000]);
    assert_ne!(calendar.undated(), original_undated.as_slice());
    assert!(rejected_expiries.is_empty());
}

fn assert_same_target_shifted_calendar(calendar: &CalendarBuild<'_>, instants: [i64; 2]) {
    assert!(calendar.dated().is_empty());
    assert_eq!(calendar.undated().len(), 2);
    assert!(calendar.rejected().is_empty());

    for (signal, instant) in calendar
        .undated()
        .iter()
        .zip(instants.map(|instant| EpochMillis::new(instant).expect("shifted instant")))
    {
        assert_eq!(signal.source_id, "acm:certificate:cert-a");
        assert_eq!(signal.instant, Some(instant));
        assert_eq!(signal.cause, UndatedCause::UnrepresentableInstant);
        assert_eq!(signal.kind, CalendarSignalKind::CertificateExpiry);
        assert_eq!(signal.target, CalendarTarget::Certificate("cert-a"));
        assert_eq!(signal.end_instant, None);
    }
}

fn assert_shifted_calendar(expiries: &[certificate_expiry::CertificateExpiry]) {
    let forward =
        build_calendar_entries(&[], &[], expiries, &[]).expect("calendar accepts mixed expiries");
    assert_eq!(forward.dated().len(), 1);
    assert_eq!(forward.undated().len(), 3);
    assert!(forward.rejected().is_empty());

    let dated_entry = forward.dated().first().expect("dated certificate expiry");
    assert_eq!(dated_entry.source_id, "acm:certificate:dated");
    assert_eq!(
        dated_entry.date.to_calendar_date(),
        (2031, time::Month::April, 5)
    );
    assert_eq!(
        dated_entry.instant.map(EpochMillis::value),
        Some(1_933_156_800_000)
    );
    assert_eq!(dated_entry.end_instant, None);
    assert_eq!(dated_entry.kind, CalendarSignalKind::CertificateExpiry);
    assert_eq!(
        dated_entry.target,
        CalendarTarget::Certificate("cert-dated")
    );

    let expected_undated = [
        (
            "cert-z",
            None,
            inventory_assessment::ops::maintenance_calendar::UndatedCause::UnknownExpiry,
        ),
        (
            "cert-a",
            Some(EpochMillis::new(253_402_302_600_000).expect("second shifted instant")),
            inventory_assessment::ops::maintenance_calendar::UndatedCause::UnrepresentableInstant,
        ),
        (
            "cert-b",
            Some(EpochMillis::new(253_402_300_800_000).expect("first shifted instant")),
            inventory_assessment::ops::maintenance_calendar::UndatedCause::UnrepresentableInstant,
        ),
    ];
    let cause_ordered_first = forward
        .undated()
        .first()
        .expect("unknown expiry sorts first");
    assert_eq!(cause_ordered_first.cause, UndatedCause::UnknownExpiry);
    assert_eq!(
        cause_ordered_first.target,
        CalendarTarget::Certificate("cert-z")
    );
    let target_ordered_first = forward
        .undated()
        .get(1)
        .expect("shifted expiry sorts second");
    assert_eq!(
        target_ordered_first.cause,
        UndatedCause::UnrepresentableInstant
    );
    assert_eq!(
        target_ordered_first.target,
        CalendarTarget::Certificate("cert-a")
    );
    for (signal, (certificate_id, instant, cause)) in forward.undated().iter().zip(expected_undated)
    {
        assert_eq!(signal.source_id, "acm:certificate:shifted");
        assert_eq!(signal.instant, instant);
        assert_eq!(signal.cause, cause);
        assert_eq!(signal.kind, CalendarSignalKind::CertificateExpiry);
        assert_eq!(signal.target, CalendarTarget::Certificate(certificate_id));
        assert_eq!(signal.end_instant, None);
    }
}

#[path = "aio10/calendar_ordering.rs"]
mod calendar_ordering;
