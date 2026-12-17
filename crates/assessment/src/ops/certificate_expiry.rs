use inventory_core::inventory::EpochMillis;
use thiserror::Error;

use super::{calendar::MAX_SOURCE_ID_BYTES, instant::parse_utc};

mod decision;

#[derive(Debug, PartialEq, Eq)]
pub struct CertificateEvidence {
    pub certificate_id: String,
    pub not_after: Option<String>,
    pub source: CertificateExpirySource,
}

pub type CertificateExpiryValue = decision::Expiry<EpochMillis>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateExpiry {
    certificate_id: String,
    expiry: CertificateExpiryValue,
    source: CertificateExpirySource,
}

impl CertificateExpiry {
    pub fn new(
        certificate_id: String,
        expiry: CertificateExpiryValue,
        source: CertificateExpirySource,
    ) -> Result<Self, CertificateEvidenceError> {
        if !decision::admitted_length(certificate_id.len(), MAX_SOURCE_ID_BYTES) {
            return Err(if certificate_id.is_empty() {
                CertificateEvidenceError::EmptyIdentity
            } else {
                CertificateEvidenceError::IdentityTooLong
            });
        }
        Ok(Self {
            certificate_id,
            expiry,
            source,
        })
    }
    pub fn certificate_id(&self) -> &str {
        &self.certificate_id
    }

    pub fn expiry(&self) -> CertificateExpiryValue {
        self.expiry
    }

    pub fn source(&self) -> &CertificateExpirySource {
        &self.source
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateExpirySource {
    source_id: String,
}

impl CertificateExpirySource {
    pub fn new(source_id: String) -> Result<Self, CertificateEvidenceError> {
        if !decision::admitted_length(source_id.len(), MAX_SOURCE_ID_BYTES) {
            return Err(if source_id.is_empty() {
                CertificateEvidenceError::EmptySource
            } else {
                CertificateEvidenceError::SourceTooLong
            });
        }
        Ok(Self { source_id })
    }

    pub fn as_str(&self) -> &str {
        &self.source_id
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum CertificateEvidenceError {
    #[error("certificate identity cannot be empty")]
    EmptyIdentity,
    #[error("certificate identity exceeds the supported byte limit")]
    IdentityTooLong,
    #[error("certificate evidence source cannot be empty")]
    EmptySource,
    #[error("certificate evidence source exceeds the supported byte limit")]
    SourceTooLong,
    #[error("invalid certificate not-after timestamp")]
    InvalidTimestamp,
}

pub fn parse_certificate_expiry(
    evidence: CertificateEvidence,
) -> Result<CertificateExpiry, CertificateEvidenceError> {
    let parsed = evidence.not_after.as_deref().map(parse_utc);
    let expiry =
        decision::resolve(parsed).map_err(|_| CertificateEvidenceError::InvalidTimestamp)?;
    CertificateExpiry::new(evidence.certificate_id, expiry, evidence.source)
}

#[cfg(kani)]
mod verification {
    use super::{
        CertificateEvidence, CertificateEvidenceError, CertificateExpirySource,
        CertificateExpiryValue, MAX_SOURCE_ID_BYTES, parse_certificate_expiry,
    };
    use inventory_core::inventory::EpochMillis;

    #[kani::proof]
    fn expiry_source_constructor_enforces_nonempty_bounded_identity() {
        let empty = CertificateExpirySource::new(String::new());
        assert_eq!(empty, Err(CertificateEvidenceError::EmptySource));

        let maximum = CertificateExpirySource::new(String::from("x").repeat(MAX_SOURCE_ID_BYTES));
        assert!(maximum.is_ok());

        let over_limit =
            CertificateExpirySource::new(String::from("x").repeat(MAX_SOURCE_ID_BYTES + 1));
        assert_eq!(over_limit, Err(CertificateEvidenceError::SourceTooLong));
    }

    #[kani::proof]
    fn missing_and_adjacent_empty_expiry_are_distinct() {
        let missing = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: None,
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });
        assert_eq!(
            missing.map(|expiry| expiry.expiry()),
            Ok(CertificateExpiryValue::Unknown)
        );

        let empty = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::new()),
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });
        assert_eq!(empty, Err(CertificateEvidenceError::InvalidTimestamp));
    }

    #[kani::proof]
    fn bounded_symbolic_certificate_expiry_preserves_and_rejects() {
        let valid = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-04-05T12:00:00.125Z")),
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });
        let present: bool = kani::any();
        let not_after = if present { Some(String::new()) } else { None };
        let candidate = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after,
            source: CertificateExpirySource::new(String::from("source"))
                .expect("valid certificate source"),
        });

        kani::cover!(valid.is_ok());
        kani::cover!(!present && candidate.is_ok());
        kani::cover!(present && candidate.is_err());
        assert_eq!(
            valid.map(|expiry| expiry.expiry()),
            Ok(CertificateExpiryValue::Known(
                EpochMillis::new(1_933_156_800_125).expect("valid epoch")
            ))
        );
        if present {
            assert_eq!(candidate, Err(CertificateEvidenceError::InvalidTimestamp));
        } else {
            assert_eq!(
                candidate.map(|expiry| expiry.expiry()),
                Ok(CertificateExpiryValue::Unknown)
            );
        }
    }

    #[kani::proof]
    fn bounded_valid_expiry_preserves_certificate_and_instant() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-04-05T12:00:00.125Z")),
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(result.is_ok(), "bounded valid expiry reachable");
        match result {
            Ok(expiry) => {
                let id = expiry.certificate_id().as_bytes();
                assert_eq!(id.len(), 6);
                for (index, byte) in b"cert-1".iter().enumerate() {
                    assert_eq!(id.get(index), Some(byte));
                }
                assert_eq!(
                    expiry.expiry(),
                    CertificateExpiryValue::Known(
                        EpochMillis::new(1_933_156_800_125).expect("valid epoch")
                    )
                );
            }
            Err(_) => assert!(false),
        }
    }

    #[kani::proof]
    fn missing_not_after_remains_unknown() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: None,
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(result.is_ok(), "missing expiry record reachable");
        match result {
            Ok(expiry) => {
                assert_eq!(expiry.expiry(), CertificateExpiryValue::Unknown);
            }
            Err(_) => assert!(false),
        }
    }

    #[kani::proof]
    fn malformed_not_after_is_rejected_without_expiry() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-02-30T00:00:00Z")),
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(result.is_err(), "malformed expiry record rejected");
        assert_eq!(result, Err(CertificateEvidenceError::InvalidTimestamp));
    }
    #[kani::proof]
    fn precision_beyond_milliseconds_is_rejected() {
        let result = parse_certificate_expiry(CertificateEvidence {
            certificate_id: String::from("cert-1"),
            not_after: Some(String::from("2031-04-05T12:00:00.1234Z")),
            source: CertificateExpirySource::new(String::from("acm:certificate:cert-1"))
                .expect("valid certificate source"),
        });
        kani::cover!(result.is_err(), "sub-millisecond expiry rejected");
        assert_eq!(result, Err(CertificateEvidenceError::InvalidTimestamp));
    }
}
