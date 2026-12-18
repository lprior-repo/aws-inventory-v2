use super::{CertificateHorizonConclusion, assess_certificate_horizon};
use crate::ops::certificate_expiry::{
    CertificateEvidence, CertificateExpiry, CertificateExpirySource, parse_certificate_expiry,
};
use inventory_core::inventory::{EpochMillis, ScopeOutcome};

const CERTIFICATE_LIMIT: usize = super::MAX_CERTIFICATE_HORIZON_RECORDS;

fn expiry(not_after: Option<&str>) -> CertificateExpiry {
    match parse_certificate_expiry(CertificateEvidence {
        certificate_id: String::from("cert-1"),
        not_after: not_after.map(String::from),
        source: match CertificateExpirySource::new(String::from("acm:kani:horizon")) {
            Ok(source) => source,
            Err(_) => kani::assert(false, "bounded source must be valid"),
        },
    }) {
        Ok(certificate) => certificate,
        Err(_) => kani::assert(false, "bounded expiry fixture must be valid"),
    }
}

fn as_of() -> EpochMillis {
    match EpochMillis::new(1_933_156_800_000) {
        Ok(value) => value,
        Err(_) => kani::assert(false, "bounded epoch must be valid"),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn complete_known_expiry_is_flagged_with_remaining_duration() {
    let certificate = expiry(Some("2031-04-05T12:00:00.125Z"));
    let assessment = assess_certificate_horizon(
        std::slice::from_ref(&certificate),
        as_of(),
        125,
        ScopeOutcome::Complete,
    );
    match assessment {
        Ok(assessment) => {
            assert_eq!(assessment.conclusion, CertificateHorizonConclusion::Findings);
            assert_eq!(assessment.flagged.len(), 1);
            assert_eq!(assessment.flagged[0].remaining_millis, 125);
            assert!(assessment.unknown.is_empty());
            kani::cover!(assessment.flagged.len() == 1);
            kani::cover!(assessment.flagged[0].remaining_millis == 125);
        }
        Err(_) => kani::assert(false, "valid bounded assessment must succeed"),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn unknown_expiry_after_success_does_not_retain_flags_or_clear_state() {
    let known = expiry(Some("2031-04-05T12:00:00.125Z"));
    let unknown = expiry(None);
    let accepted = assess_certificate_horizon(
        std::slice::from_ref(&known),
        as_of(),
        125,
        ScopeOutcome::Complete,
    );
    match accepted {
        Ok(assessment) => assert_eq!(assessment.conclusion, CertificateHorizonConclusion::Findings),
        Err(_) => kani::assert(false, "known bounded assessment must succeed"),
    }

    let adverse = assess_certificate_horizon(
        std::slice::from_ref(&unknown),
        as_of(),
        125,
        ScopeOutcome::Complete,
    );
    match adverse {
        Ok(assessment) => {
            assert_eq!(assessment.conclusion, CertificateHorizonConclusion::Unknown);
            assert!(assessment.flagged.is_empty());
            assert_eq!(assessment.unknown.len(), 1);
            kani::cover!(assessment.unknown.len() == 1 && assessment.flagged.is_empty());
        }
        Err(_) => kani::assert(false, "unknown is a represented outcome"),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn partial_inventory_without_findings_is_not_clear() {
    let certificate = expiry(Some("2031-04-05T12:00:00.125Z"));
    let assessment = assess_certificate_horizon(
        std::slice::from_ref(&certificate),
        as_of(),
        124,
        ScopeOutcome::Partial,
    );
    match assessment {
        Ok(assessment) => {
            assert!(assessment.flagged.is_empty());
            assert_eq!(assessment.conclusion, CertificateHorizonConclusion::Unknown);
            kani::cover!(assessment.flagged.is_empty());
            kani::cover!(assessment.conclusion == CertificateHorizonConclusion::Unknown);
        }
        Err(_) => kani::assert(false, "partial bounded assessment must be represented"),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn adjacent_and_invalid_values_preserve_the_boundary_contract() {
    let certificate = expiry(Some("2031-04-05T12:00:00.125Z"));
    let exact = assess_certificate_horizon(
        std::slice::from_ref(&certificate),
        as_of(),
        125,
        ScopeOutcome::Complete,
    );
    let adjacent = assess_certificate_horizon(
        std::slice::from_ref(&certificate),
        as_of(),
        124,
        ScopeOutcome::Complete,
    );
    let invalid = assess_certificate_horizon(&[], as_of(), -1, ScopeOutcome::Complete);
    assert!(matches!(exact, Ok(ref assessment) if assessment.flagged.len() == 1));
    assert!(matches!(adjacent, Ok(ref assessment) if assessment.flagged.is_empty()));
    assert_eq!(invalid, Err(super::CertificateHorizonError::InvalidHorizon));
    kani::cover!(matches!(exact, Ok(ref assessment) if assessment.flagged.len() == 1));
    kani::cover!(matches!(adjacent, Ok(ref assessment) if assessment.flagged.is_empty()));
    kani::cover!(matches!(invalid, Err(super::CertificateHorizonError::InvalidHorizon)));
}

#[kani::proof]
#[kani::unwind(8)]
fn certificate_coverage_limit_is_enforced() {
    let certificates = vec![expiry(None); CERTIFICATE_LIMIT + 1];
    let assessment = assess_certificate_horizon(
        &certificates,
        as_of(),
        0,
        ScopeOutcome::Complete,
    );
    assert_eq!(assessment, Err(super::CertificateHorizonError::InputLimitExceeded));
    kani::cover!(certificates.len() == CERTIFICATE_LIMIT + 1);
}
