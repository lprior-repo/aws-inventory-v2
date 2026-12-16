use sha2::{Digest, Sha256};

use decision::{
    absent_never_zero, amount_basis_code, estimate_is_absent, estimate_is_known_zero,
    observation_key_eq,
};

pub use decision::{
    AmountBasis, BASIS_ABSENT, BASIS_GROSS, BASIS_INCREMENTAL, BASIS_KNOWN_ZERO, BASIS_UNCERTAIN,
};

pub const MAX_RULE_ID_BYTES: usize = 256;
pub const MAX_RULE_VERSION_BYTES: usize = 64;
pub const MAX_SUBJECT_KEY_BYTES: usize = 256;
pub const MAX_EVIDENCE_SOURCE_BYTES: usize = 128;
pub const MAX_CONFIDENCE_PERMILLE: u16 = 1000;
pub const STABLE_ID_BYTES: usize = 32;
pub const MAX_LOG_ENTRIES: usize = 1024;
pub const LENGTH_PREFIX_BYTES: usize = 8;
const DOMAIN_TAG: u8 = 0xA1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FactError {
    #[error("field {field} is empty")]
    EmptyField { field: Field },
    #[error("field {field} has {len} bytes, max {max}")]
    FieldTooLong { field: Field, len: usize, max: usize },
    #[error("confidence_permille {value} exceeds max")]
    ConfidenceOutOfRange { value: u16 },
    #[error("basis code {code} conflicts with absent/zero exclusivity")]
    BasisCodeConflict { code: u8 },
    #[error("finding log at capacity {capacity}")]
    LogFull { capacity: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    RuleId,
    RuleVersion,
    SubjectKey,
    EvidenceSource,
}

impl Field {
    pub fn max_bytes(self) -> usize {
        match self {
            Field::RuleId => MAX_RULE_ID_BYTES,
            Field::RuleVersion => MAX_RULE_VERSION_BYTES,
            Field::SubjectKey => MAX_SUBJECT_KEY_BYTES,
            Field::EvidenceSource => MAX_EVIDENCE_SOURCE_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StableId([u8; STABLE_ID_BYTES]);

impl StableId {
    pub fn as_bytes(&self) -> &[u8; STABLE_ID_BYTES] {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObservationKey {
    stable_id: [u8; STABLE_ID_BYTES],
    period: u64,
}

impl ObservationKey {
    pub fn stable_id(&self) -> StableId {
        StableId(self.stable_id)
    }

    pub fn period(&self) -> u64 {
        self.period
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoverageClass {
    Fresh,
    Stale,
    Partial,
    NoCoverage,
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReasonCode {
    FieldAbsent,
    PartialCoverage,
    StaleWindow,
    SourceUnreadable,
    RuleVersionMismatch,
    SuppressionExpired,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Envelope {
    coverage_class: CoverageClass,
    reason_code: ReasonCode,
    observed_at_ms: u64,
    confidence_permille: u16,
    amount_basis: AmountBasis,
}

impl Envelope {
    pub fn new(
        coverage_class: CoverageClass,
        reason_code: ReasonCode,
        observed_at_ms: u64,
        confidence_permille: u16,
        amount_basis: AmountBasis,
    ) -> Result<Self, FactError> {
        if confidence_permille > MAX_CONFIDENCE_PERMILLE {
            return Err(FactError::ConfidenceOutOfRange {
                value: confidence_permille,
            });
        }
        let code = amount_basis_code(amount_basis);
        if matches!(amount_basis, AmountBasis::Absent | AmountBasis::KnownZero)
            && !absent_never_zero(code)
        {
            return Err(FactError::BasisCodeConflict { code });
        }
        Ok(Self {
            coverage_class,
            reason_code,
            observed_at_ms,
            confidence_permille,
            amount_basis,
        })
    }

    pub fn coverage_class(&self) -> CoverageClass {
        self.coverage_class
    }

    pub fn reason_code(&self) -> ReasonCode {
        self.reason_code
    }

    pub fn observed_at_ms(&self) -> u64 {
        self.observed_at_ms
    }

    pub fn confidence_permille(&self) -> u16 {
        self.confidence_permille
    }

    pub fn amount_basis(&self) -> AmountBasis {
        self.amount_basis
    }

    pub fn amount_basis_code(&self) -> u8 {
        amount_basis_code(self.amount_basis)
    }

    pub fn estimate_is_absent(&self) -> bool {
        estimate_is_absent(self.amount_basis)
    }

    pub fn estimate_is_known_zero(&self) -> bool {
        estimate_is_known_zero(self.amount_basis)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finding {
    rule_id: [u8; MAX_RULE_ID_BYTES],
    rule_id_len: u16,
    rule_version: [u8; MAX_RULE_VERSION_BYTES],
    rule_version_len: u16,
    subject_key: [u8; MAX_SUBJECT_KEY_BYTES],
    subject_key_len: u16,
    evidence_source: [u8; MAX_EVIDENCE_SOURCE_BYTES],
    evidence_source_len: u16,
    stable_id: [u8; STABLE_ID_BYTES],
    period: u64,
    envelope: Envelope,
}

impl Finding {
    pub fn new(
        rule_id: &[u8],
        rule_version: &[u8],
        subject_key: &[u8],
        evidence_source: &[u8],
        period: u64,
        envelope: Envelope,
    ) -> Result<Self, FactError> {
        let stable_id = stable_digest(rule_id, rule_version, subject_key, evidence_source)?;
        Ok(Self {
            rule_id: fixed_field::<MAX_RULE_ID_BYTES>(rule_id, Field::RuleId)?,
            rule_id_len: rule_id.len() as u16,
            rule_version: fixed_field::<MAX_RULE_VERSION_BYTES>(rule_version, Field::RuleVersion)?,
            rule_version_len: rule_version.len() as u16,
            subject_key: fixed_field::<MAX_SUBJECT_KEY_BYTES>(subject_key, Field::SubjectKey)?,
            subject_key_len: subject_key.len() as u16,
            evidence_source: fixed_field::<MAX_EVIDENCE_SOURCE_BYTES>(evidence_source, Field::EvidenceSource)?,
            evidence_source_len: evidence_source.len() as u16,
            stable_id,
            period,
            envelope,
        })
    }

    pub fn with_envelope(mut self, envelope: Envelope) -> Self {
        self.envelope = envelope;
        self
    }

    pub fn rule_id(&self) -> &[u8] {
        &self.rule_id[..self.rule_id_len as usize]
    }

    pub fn rule_version(&self) -> &[u8] {
        &self.rule_version[..self.rule_version_len as usize]
    }

    pub fn subject_key(&self) -> &[u8] {
        &self.subject_key[..self.subject_key_len as usize]
    }

    pub fn evidence_source(&self) -> &[u8] {
        &self.evidence_source[..self.evidence_source_len as usize]
    }

    pub fn stable_id(&self) -> StableId {
        StableId(self.stable_id)
    }

    pub fn period(&self) -> u64 {
        self.period
    }

    pub fn envelope(&self) -> &Envelope {
        &self.envelope
    }

    pub fn observation_key(&self) -> ObservationKey {
        ObservationKey {
            stable_id: self.stable_id,
            period: self.period,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DedupOutcome {
    Added,
    Duplicate { observation_key: ObservationKey },
}

#[derive(Debug, Default)]
pub struct FindingLog {
    entries: Vec<Finding>,
}

impl FindingLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, finding: &Finding) -> Result<DedupOutcome, FactError> {
        if self.entries.len() >= MAX_LOG_ENTRIES {
            return Err(FactError::LogFull {
                capacity: MAX_LOG_ENTRIES,
            });
        }
        let key = finding.observation_key();
        if let Some(existing) = self
            .entries
            .iter()
            .find(|entry| observation_key_eq(existing.stable_id, existing.period, key.stable_id, key.period))
        {
            return Ok(DedupOutcome::Duplicate {
                observation_key: existing.observation_key(),
            });
        }
        self.entries.push(*finding);
        Ok(DedupOutcome::Added)
    }

    pub fn entries(&self) -> &[Finding] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn fixed_field<const N: usize>(field: &[u8], field_name: Field) -> Result<[u8; N], FactError> {
    validate_field(field, field_name)?;
    let mut buf = [0u8; N];
    buf[..field.len()].copy_from_slice(field);
    Ok(buf)
}

fn validate_field(field: &[u8], field_name: Field) -> Result<(), FactError> {
    if field.is_empty() {
        return Err(FactError::EmptyField { field: field_name });
    }
    let max = field_name.max_bytes();
    if field.len() > max {
        return Err(FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max,
        });
    }
    Ok(())
}

pub fn frame_into(out: &mut [u8], field: &[u8], field_name: Field) -> Result<usize, FactError> {
    let max_bytes = field_name.max_bytes();
    if field.len() > max_bytes {
        return Err(FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max: max_bytes,
        });
    }
    let needed = LENGTH_PREFIX_BYTES + field.len();
    if out.len() < needed {
        return Err(FactError::FieldTooLong {
            field: field_name,
            len: field.len(),
            max: max_bytes,
        });
    }
    out[..LENGTH_PREFIX_BYTES].copy_from_slice(&(field.len() as u64).to_le_bytes());
    out[LENGTH_PREFIX_BYTES..needed].copy_from_slice(field);
    Ok(needed)
}

pub fn stable_digest(
    rule_id: &[u8],
    rule_version: &[u8],
    subject_key: &[u8],
    evidence_source: &[u8],
) -> Result<[u8; STABLE_ID_BYTES], FactError> {
    let mut hasher = Sha256::new();
    hasher.update([DOMAIN_TAG]);
    let mut buf = [0u8; LENGTH_PREFIX_BYTES + MAX_RULE_ID_BYTES];
    for (field, name) in [
        (rule_id, Field::RuleId),
        (rule_version, Field::RuleVersion),
        (subject_key, Field::SubjectKey),
        (evidence_source, Field::EvidenceSource),
    ] {
        let written = frame_into(&mut buf, field, name)?;
        hasher.update(&buf[..written]);
    }
    Ok(hasher.finalize().into())
}

#[cfg(kani)]
mod proofs;