use inventory_core::EpochMillis;
use thiserror::Error;

use super::instant::parse_utc;

mod decision;

#[derive(Debug, PartialEq, Eq)]
pub struct CertificateEvidence {
    pub certificate_id: String,
    pub not_after: Option<String>,
    pub source: CertificateExpirySource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateExpiry {
    pub certificate_id: String,
    pub not_after: Option<EpochMillis>,
    pub status: CertificateExpiryStatus,
    pub source: CertificateExpirySource,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateExpirySource {
    pub source_id: String,
}

impl CertificateExpirySource {
    pub fn as_str(&self) -> &str {
        &self.source_id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CertificateExpiryStatus {
    Known,
    UnknownExpiry,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum CertificateEvidenceError {
    #[error("certificate identity cannot be empty")]
    EmptyIdentity,
    #[error("certificate evidence source cannot be empty")]
    EmptySource,
    #[error("invalid certificate not-after timestamp")]
    InvalidTimestamp,
}

pub fn parse_certificate_expiry(
    evidence: CertificateEvidence,
) -> Result<CertificateExpiry, CertificateEvidenceError> {
    if evidence.certificate_id.is_empty() {
        return Err(CertificateEvidenceError::EmptyIdentity);
    }
    if evidence.source.source_id.is_empty() {
        return Err(CertificateEvidenceError::EmptySource);
    }
    let not_after = match evidence.not_after {
        Some(value) => {
            Some(parse_utc(&value).map_err(|_| CertificateEvidenceError::InvalidTimestamp)?)
        }
        None => None,
    };
    let status = if decision::expiry_is_known(not_after.map(EpochMillis::value)) {
        CertificateExpiryStatus::Known
    } else {
        CertificateExpiryStatus::UnknownExpiry
    };
    Ok(CertificateExpiry {
        certificate_id: evidence.certificate_id,
        not_after,
        status,
        source: evidence.source,
    })
}

#[cfg(kani)]
mod verification {
    use super::{
        CertificateEvidence, CertificateEvidenceError, CertificateExpirySource,
        CertificateExpiryStatus, parse_certificate_expiry,
    };
    use inventory_core::EpochMillis;

    #[kani::proof]
    fn bounded_valid_expiry_preserves_certificate_and_instant() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-04-05T12:00:00.125Z")),
            source: CertificateExpirySource {
                source_id: String::from("acm:certificate:cert-1"),
            },
        });
        kani::cover!(result.is_ok(), "bounded valid expiry reachable");
        match result {
            Ok(expiry) => {
                assert_eq!(expiry.certificate_id, "cert-1");
                assert_eq!(
                    expiry.not_after.map(EpochMillis::value),
                    Some(1_933_156_800_125)
                );
                assert_eq!(expiry.status, CertificateExpiryStatus::Known);
            }
            Err(_) => assert!(false),
        }
    }

    #[kani::proof]
    fn missing_not_after_remains_unknown() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: None,
            source: CertificateExpirySource {
                source_id: String::from("acm:certificate:cert-1"),
            },
        });
        kani::cover!(result.is_ok(), "missing expiry record reachable");
        match result {
            Ok(expiry) => {
                assert_eq!(expiry.not_after, None);
                assert_eq!(expiry.status, CertificateExpiryStatus::UnknownExpiry);
            }
            Err(_) => assert!(false),
        }
    }

    #[kani::proof]
    fn malformed_not_after_is_rejected_without_expiry() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-02-30T00:00:00Z")),
            source: CertificateExpirySource {
                source_id: String::from("acm:certificate:cert-1"),
            },
        });
        kani::cover!(result.is_err(), "malformed expiry record rejected");
        assert_eq!(result, Err(CertificateEvidenceError::InvalidTimestamp));
    }
}
