use inventory_assessment::ops::{certificate_expiry, instant};
use inventory_core::EpochMillis;

fn evidence(not_after: Option<&str>) -> certificate_expiry::CertificateEvidence {
    certificate_expiry::CertificateEvidence {
        certificate_id: String::from("cert-1"),
        not_after: not_after.map(String::from),
        source: certificate_expiry::CertificateExpirySource {
            source_id: String::from("acm:certificate:cert-1"),
        },
    }
}

#[test]
fn valid_certificate_expiry_preserves_identity_source_and_millisecond_instant() {
    let expiry =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("valid certificate expiry");

    assert_eq!(expiry.certificate_id, "cert-1");
    assert_eq!(
        expiry.not_after,
        Some(EpochMillis::new(1_933_156_800_125).expect("valid epoch"))
    );
    assert_eq!(
        expiry.status,
        certificate_expiry::CertificateExpiryStatus::Known
    );
    assert_eq!(expiry.source.as_str(), "acm:certificate:cert-1");
}

#[test]
fn repeated_certificate_parse_returns_the_same_observable_result() {
    let first =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("first parse");
    let second =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("repeat parse");

    assert_eq!(first, second);
}

#[test]
fn invalid_timestamp_after_success_is_rejected_without_reusing_expiry() {
    let valid =
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-04-05T12:00:00.125Z")))
            .expect("valid expiry");
    assert_eq!(
        valid.status,
        certificate_expiry::CertificateExpiryStatus::Known
    );

    assert_eq!(
        certificate_expiry::parse_certificate_expiry(evidence(Some("2031-02-30T00:00:00Z",))),
        Err(certificate_expiry::CertificateEvidenceError::InvalidTimestamp)
    );
}

#[test]
fn absent_certificate_expiry_remains_unknown() {
    let expiry = certificate_expiry::parse_certificate_expiry(evidence(None))
        .expect("missing expiry remains valid evidence");

    assert_eq!(expiry.not_after, None);
    assert_eq!(
        expiry.status,
        certificate_expiry::CertificateExpiryStatus::UnknownExpiry
    );
    assert_eq!(expiry.certificate_id, "cert-1");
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
    let evidence = certificate_expiry::CertificateEvidence {
        source: certificate_expiry::CertificateExpirySource {
            source_id: String::new(),
        },
        ..evidence(None)
    };

    assert_eq!(
        certificate_expiry::parse_certificate_expiry(evidence),
        Err(certificate_expiry::CertificateEvidenceError::EmptySource)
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
        instant::parse_utc("2031-04-05T12:00:00.1234Z"),
        Err(instant::InstantError::Precision)
    );
    assert_eq!(
        instant::parse_utc("2031-04-05T12:00:00.123000Z"),
        Err(instant::InstantError::Precision)
    );
}
