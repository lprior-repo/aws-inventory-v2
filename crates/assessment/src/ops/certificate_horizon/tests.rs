use super::{CertificateHorizonConclusion, CertificateHorizonError, assess_certificate_horizon};
use crate::ops::certificate_expiry::{
    CertificateEvidence, CertificateExpiry, CertificateExpirySource, parse_certificate_expiry,
};
use inventory_core::inventory::{EpochMillis, ScopeOutcome};

const SOURCE: &str = "acm:certificate:horizon-test";

fn certificate(not_after: Option<&str>) -> CertificateExpiry {
    parse_certificate_expiry(CertificateEvidence {
        certificate_id: String::from("cert-1"),
        not_after: not_after.map(String::from),
        source: CertificateExpirySource::new(String::from(SOURCE)).expect("test source is valid"),
    })
    .expect("test certificate evidence is valid")
}

fn epoch(value: i64) -> EpochMillis {
    EpochMillis::new(value).expect("test epoch is non-negative")
}

#[test]
fn known_expiry_inside_horizon_reports_remaining_milliseconds() {
    let certificate = certificate(Some("2031-04-05T12:00:00.125Z"));
    let as_of = epoch(1_933_156_800_000);
    let assessment = assess_certificate_horizon(
        std::slice::from_ref(&certificate),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("valid horizon assessment");

    assert_eq!(
        assessment.conclusion(),
        CertificateHorizonConclusion::Findings
    );
    assert_eq!(assessment.coverage(), ScopeOutcome::Complete);
    assert_eq!(assessment.flagged().len(), 1);
    let flag = assessment.flagged().first().expect("one expiry is flagged");
    assert_eq!(flag.certificate().certificate_id(), "cert-1");
    assert_eq!(flag.remaining_millis(), 125);
    assert!(assessment.unknown().is_empty());
}

#[test]
fn unknown_expiry_after_known_assessment_remains_unknown_without_stale_flags() {
    let known = certificate(Some("2031-04-05T12:00:00.125Z"));
    let unknown = certificate(None);
    let as_of = epoch(1_933_156_800_000);
    let accepted = assess_certificate_horizon(
        std::slice::from_ref(&known),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("known expiry assessment");
    assert_eq!(
        accepted.conclusion(),
        CertificateHorizonConclusion::Findings
    );

    let adverse = assess_certificate_horizon(
        std::slice::from_ref(&unknown),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("unknown expiry is represented, not rejected");

    assert_eq!(adverse.conclusion(), CertificateHorizonConclusion::Unknown);
    assert!(adverse.flagged().is_empty());
    let next_unknown = adverse
        .unknown()
        .first()
        .expect("unknown expiry is retained");
    assert_eq!(next_unknown.certificate_id(), "cert-1");
}

#[test]
fn incomplete_coverage_with_no_flags_cannot_conclude_clear() {
    let certificate = certificate(Some("2031-04-05T12:00:00.125Z"));
    let assessment = assess_certificate_horizon(
        std::slice::from_ref(&certificate),
        epoch(1_933_156_800_000),
        124,
        ScopeOutcome::Partial,
    )
    .expect("partial inventory is represented");

    assert!(assessment.flagged().is_empty());
    assert_eq!(assessment.coverage(), ScopeOutcome::Partial);
    assert_eq!(
        assessment.conclusion(),
        CertificateHorizonConclusion::Unknown
    );
}

#[test]
fn horizon_includes_expiry_exactly_at_boundary_and_rejects_negative_horizons() {
    let certificate = certificate(Some("2031-04-05T12:00:00.125Z"));
    let as_of = epoch(1_933_156_800_000);
    let at_boundary = assess_certificate_horizon(
        std::slice::from_ref(&certificate),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("boundary expiry assessment");
    let before_boundary = assess_certificate_horizon(
        std::slice::from_ref(&certificate),
        as_of,
        124,
        ScopeOutcome::Complete,
    )
    .expect("expiry outside horizon assessment");

    assert_eq!(at_boundary.flagged().len(), 1);
    assert!(before_boundary.flagged().is_empty());
    assert_eq!(
        before_boundary.conclusion(),
        CertificateHorizonConclusion::Clear
    );
    assert_eq!(
        assess_certificate_horizon(&[], as_of, -1, ScopeOutcome::Complete),
        Err(CertificateHorizonError::InvalidHorizon),
    );
}
