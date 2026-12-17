use inventory_assessment::ops::{
    certificate_expiry, instant,
    maintenance_calendar::{CalendarSignalKind, CalendarTarget, build_calendar_entries},
};
use inventory_core::inventory::EpochMillis;

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

fn evidence(not_after: Option<&str>) -> certificate_expiry::CertificateEvidence {
    certificate_expiry::CertificateEvidence {
        certificate_id: String::from("cert-1"),
        not_after: not_after.map(String::from),
        source: certificate_expiry::CertificateExpirySource::new(String::from(
            "acm:certificate:cert-1",
        ))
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
    let distinct =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.126Z")))
            .expect("distinct expiry");

    assert_eq!(first, second);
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

    for invalid in ["", "2031-02-30T00:00:00Z"] {
        assert_eq!(
            certificate_expiry::parse_certificate_expiry(evidence(Some(invalid))),
            Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
        );
    }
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
    let maximum = String::from("x").repeat(4096);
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
fn parsed_certificate_expiry_flows_through_calendar_consumer() -> Result<(), String> {
    let attempt = |timestamp| certificate_expiry::parse_certificate_expiry(evidence(timestamp));
    fn publish(
        checked: &Result<
            certificate_expiry::CertificateExpiry,
            certificate_expiry::CertificateEvidenceError,
        >,
    ) -> inventory_assessment::ops::maintenance_calendar::CalendarBuild<'_> {
        let expiries = match checked {
            Ok(value) => std::slice::from_ref(value),
            Err(_) => &[],
        };
        build_calendar_entries(&[], &[], expiries, &[])
    }
    let first = attempt(Some("2031-04-05T12:00:00.125Z"));
    let repeat = attempt(Some("2031-04-05T12:00:00.125Z"));
    let calendar = publish(&first);
    let repeated_calendar = publish(&repeat);

    check_eq!(calendar.dated.len(), 1);
    check!(calendar.undated.is_empty());
    assert_eq!(repeated_calendar, calendar);
    for entry in calendar.dated.iter() {
        check_eq!(entry.source_id, "acm:certificate:cert-1");
        check_eq!(
            entry.instant.map(EpochMillis::value),
            Some(1_933_156_800_125)
        );
        check_eq!(&entry.kind, &CalendarSignalKind::CertificateExpiry);
        match &entry.target {
            CalendarTarget::Certificate(certificate_id) => {
                check_eq!(*certificate_id, "cert-1");
            }
            _ => return Err(String::from("calendar changed parsed certificate target")),
        }
    }

    let rejected = attempt(Some("2031-02-30T00:00:00Z"));
    check_eq!(
        rejected,
        Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
    );
    let after_rejection = publish(&rejected);
    assert!(after_rejection.dated.is_empty() && after_rejection.undated.is_empty());
    assert_eq!(publish(&first), calendar);
    assert_eq!(publish(&repeat), repeated_calendar);

    let unknown = match certificate_expiry::parse_certificate_expiry(evidence(None)) {
        Ok(expiry) => expiry,
        Err(error) => return Err(format!("missing certificate expiry rejected: {error:?}")),
    };
    let unknown_calendar = build_calendar_entries(&[], &[], std::slice::from_ref(&unknown), &[]);
    check_eq!(unknown_calendar.dated.len(), 0);
    check_eq!(unknown_calendar.undated.len(), 1);
    let signal = match unknown_calendar.undated.first() {
        Some(signal) => signal,
        None => return Err(String::from("calendar omitted unknown certificate expiry")),
    };
    check_eq!(signal.instant, None);
    check_eq!(signal.source_id, "acm:certificate:cert-1");
    check_eq!(
        signal.cause,
        inventory_assessment::ops::maintenance_calendar::UndatedCause::UnknownExpiry
    );
    match &signal.target {
        CalendarTarget::Certificate(certificate_id) => {
            check_eq!(*certificate_id, "cert-1");
        }
        _ => return Err(String::from("calendar changed unknown certificate target")),
    }
    Ok(())
}
