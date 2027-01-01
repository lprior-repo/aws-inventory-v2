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

use inventory_assessment::ops::certificate_expiry::{
    CertificateEvidence, CertificateExpiry, CertificateExpirySource, parse_certificate_expiry,
};
use inventory_assessment::ops::certificate_horizon::{
    CertificateHorizonConclusion, assess_certificate_horizon,
};
use inventory_core::inventory::{EpochMillis, ScopeOutcome};

const AS_OF_MILLIS: i64 = 1_933_156_800_000;
const EXPIRY_AT_125_MILLIS: &str = "2031-04-05T12:00:00.125Z";

fn epoch(value: i64) -> EpochMillis {
    EpochMillis::new(value).expect("test epoch is non-negative")
}

fn certificate(id: &str, not_after: Option<&str>) -> CertificateExpiry {
    parse_certificate_expiry(CertificateEvidence {
        certificate_id: id.to_owned(),
        not_after: not_after.map(str::to_owned),
        source: CertificateExpirySource::new(format!("acm:certificate:{id}"))
            .expect("test source is valid"),
    })
    .expect("test certificate evidence is valid")
}

#[test]
fn expiry_is_flagged_at_the_inclusive_horizon_boundary_but_not_one_millisecond_beyond_it() {
    let known = certificate("cert-boundary", Some(EXPIRY_AT_125_MILLIS));
    let as_of = epoch(AS_OF_MILLIS);
    let at_boundary = assess_certificate_horizon(
        std::slice::from_ref(&known),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("valid boundary assessment");
    let adjacent_horizon = assess_certificate_horizon(
        std::slice::from_ref(&known),
        as_of,
        124,
        ScopeOutcome::Complete,
    )
    .expect("valid adjacent assessment");

    assert_eq!(
        at_boundary.conclusion(),
        CertificateHorizonConclusion::Findings
    );
    let boundary_flag = at_boundary
        .flagged()
        .first()
        .expect("boundary expiry is flagged");
    assert_eq!(
        boundary_flag.certificate().certificate_id(),
        "cert-boundary"
    );
    assert_eq!(boundary_flag.remaining_millis(), 125);
    assert!(at_boundary.unknown().is_empty());
    assert_eq!(
        adjacent_horizon.conclusion(),
        CertificateHorizonConclusion::Clear
    );
    assert!(adjacent_horizon.flagged().is_empty());
    assert!(adjacent_horizon.unknown().is_empty());
}

#[test]
fn expiry_at_as_of_is_included_and_a_stale_expiry_is_not_flagged() {
    let at_as_of = certificate("cert-now", Some("2031-04-05T12:00:00.000Z"));
    let stale = certificate("cert-stale", Some("2031-04-05T11:59:59.999Z"));
    let as_of = epoch(AS_OF_MILLIS);
    let now = assess_certificate_horizon(
        std::slice::from_ref(&at_as_of),
        as_of,
        0,
        ScopeOutcome::Complete,
    )
    .expect("valid zero-horizon assessment");
    let past = assess_certificate_horizon(
        std::slice::from_ref(&stale),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("valid stale-certificate assessment");

    assert_eq!(now.conclusion(), CertificateHorizonConclusion::Findings);
    let now_flag = now.flagged().first().expect("expiry at as-of is flagged");
    assert_eq!(now_flag.remaining_millis(), 0);
    assert_eq!(past.conclusion(), CertificateHorizonConclusion::Clear);
    assert!(past.flagged().is_empty());
    assert!(past.unknown().is_empty());
}

#[test]
fn unknown_expiry_after_success_is_unknown_and_a_later_valid_assessment_recovers() {
    let known = certificate("cert-known", Some(EXPIRY_AT_125_MILLIS));
    let unknown = certificate("cert-unknown", None);
    let as_of = epoch(AS_OF_MILLIS);
    let accepted = assess_certificate_horizon(
        std::slice::from_ref(&known),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("valid known-expiry assessment");
    let adverse = assess_certificate_horizon(
        std::slice::from_ref(&unknown),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("unknown expiry is represented as unknown");
    let recovered = assess_certificate_horizon(
        std::slice::from_ref(&known),
        as_of,
        125,
        ScopeOutcome::Complete,
    )
    .expect("valid assessment recovers after unknown evidence");

    assert_eq!(
        accepted.conclusion(),
        CertificateHorizonConclusion::Findings
    );
    assert_eq!(accepted.coverage(), ScopeOutcome::Complete);
    let accepted_flag = accepted.flagged().first().expect("known expiry is flagged");
    assert_eq!(accepted_flag.certificate().certificate_id(), "cert-known");
    assert_eq!(accepted_flag.remaining_millis(), 125);
    assert_eq!(adverse.conclusion(), CertificateHorizonConclusion::Unknown);
    assert!(adverse.flagged().is_empty());
    let next_unknown = adverse
        .unknown()
        .first()
        .expect("unknown expiry is retained");
    assert_eq!(next_unknown.certificate_id(), "cert-unknown");
    assert_eq!(
        recovered.conclusion(),
        CertificateHorizonConclusion::Findings
    );
    assert_eq!(recovered.coverage(), ScopeOutcome::Complete);
    let recovered_flag = recovered
        .flagged()
        .first()
        .expect("known expiry is flagged again");
    assert_eq!(recovered_flag.certificate().certificate_id(), "cert-known");
    assert_eq!(recovered_flag.remaining_millis(), 125);
    assert!(recovered.unknown().is_empty());
}

#[test]
fn partial_coverage_without_flags_cannot_conclude_clear() {
    let outside = certificate("cert-outside", Some("2031-04-05T12:00:00.126Z"));
    let assessment = assess_certificate_horizon(
        std::slice::from_ref(&outside),
        epoch(AS_OF_MILLIS),
        125,
        ScopeOutcome::Partial,
    )
    .expect("partial coverage is represented");

    assert_eq!(assessment.coverage(), ScopeOutcome::Partial);
    assert_eq!(
        assessment.conclusion(),
        CertificateHorizonConclusion::Unknown
    );
    assert!(assessment.flagged().is_empty());
    assert!(assessment.unknown().is_empty());
}

#[test]
fn mixed_expiry_list_preserves_findings_and_unknown_evidence() {
    let flagged = certificate("cert-flagged", Some(EXPIRY_AT_125_MILLIS));
    let outside = certificate("cert-outside", Some("2031-04-05T12:00:00.126Z"));
    let unknown = certificate("cert-unknown", None);
    let certificates = [flagged, outside, unknown];
    let assessment = assess_certificate_horizon(
        &certificates,
        epoch(AS_OF_MILLIS),
        125,
        ScopeOutcome::Complete,
    )
    .expect("valid mixed-list assessment");

    assert_eq!(
        assessment.conclusion(),
        CertificateHorizonConclusion::Unknown
    );
    assert_eq!(assessment.flagged().len(), 1);
    let flag = assessment
        .flagged()
        .first()
        .expect("known expiry is flagged");
    assert_eq!(flag.certificate().certificate_id(), "cert-flagged");
    assert_eq!(flag.remaining_millis(), 125);
    assert_eq!(assessment.unknown().len(), 1);
    let next_unknown = assessment
        .unknown()
        .first()
        .expect("unknown expiry is retained");
    assert_eq!(next_unknown.certificate_id(), "cert-unknown");
}

#[test]
fn maximum_i64_horizon_accepts_a_known_future_expiry_with_exact_remaining_duration() {
    let known = certificate("cert-max-horizon", Some(EXPIRY_AT_125_MILLIS));
    let assessment = assess_certificate_horizon(
        std::slice::from_ref(&known),
        epoch(0),
        i64::MAX,
        ScopeOutcome::Complete,
    )
    .expect("maximum horizon is valid");

    assert_eq!(
        assessment.conclusion(),
        CertificateHorizonConclusion::Findings
    );
    let flag = assessment
        .flagged()
        .first()
        .expect("future expiry is flagged");
    assert_eq!(flag.certificate().certificate_id(), "cert-max-horizon");
    assert_eq!(flag.remaining_millis(), 1_933_156_800_125);
    assert!(assessment.unknown().is_empty());
}
