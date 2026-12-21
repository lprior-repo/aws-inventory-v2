use super::{CheckId, Classification, S3ObjectEvidence, TierRates, classify};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, FindingLog, ObservationInput, ReasonCode,
};
use crate::evidence::view::scoped_resource_subject_key;
use inventory_core::inventory::ResourceKey;

/// One object-level observation from an upstream S3 inventory adapter.
/// Missing fields stay `None`; this input carries no inferred price or TTL.
pub struct S3ObjectObservation<'a> {
    pub resource: &'a ResourceKey,
    pub source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub report_period: u64,
    pub observed_at_ms: u64,
    pub evidence: S3ObjectEvidence,
    pub check: CheckId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectAssessment {
    pub classification: Classification,
    pub finding: Option<DedupOutcome>,
}

/// Assesses one S3 observation and records its finding through the shared
/// evidence log. Callers receive the current classification even when a prior
/// finding was deduplicated or replaced.
pub fn assess_object(
    log: &mut FindingLog,
    observation: &S3ObjectObservation<'_>,
    rates: TierRates,
    threshold: i128,
) -> Result<ObjectAssessment, FactError> {
    let classification = classify(observation.check, observation.evidence, rates, threshold);
    let finding = record_classification(log, observation, classification)?;
    Ok(ObjectAssessment {
        classification,
        finding,
    })
}

fn record_classification(
    log: &mut FindingLog,
    observation: &S3ObjectObservation<'_>,
    classification: Classification,
) -> Result<Option<DedupOutcome>, FactError> {
    let resolves_expiry = observation.check == CheckId::TemporaryExportExpiry
        && matches!(classification, Classification::BelowThreshold { .. });
    if !matches!(
        classification,
        Classification::NotAssessed(_) | Classification::HygieneFlag
    ) && !resolves_expiry
    {
        return Ok(None);
    }
    let subject_key = scoped_resource_subject_key(observation.resource);
    let mut scope = Vec::new();
    scope
        .try_reserve_exact(16)
        .map_err(|_| FactError::AllocationFailed)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(observation.resource.account.as_str().as_bytes());
    let context = EvidenceContext::known(Eligibility::Eligible, &scope)?;
    let (coverage_class, reason_code, amount_basis) = match classification {
        Classification::NotAssessed(_) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
        Classification::HygieneFlag => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        ),
        Classification::BelowThreshold { .. } => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        ),
        Classification::Priced { .. } | Classification::NotEligible => {
            unreachable!("non-finding classifications returned above")
        }
    };
    log.record_observation(ObservationInput {
        rule_id: observation.check.rule_id(),
        rule_version: b"2",
        subject_key: &subject_key,
        evidence_source: observation.source,
        evidence_reference: observation.evidence_reference,
        period: observation.report_period,
        context,
        coverage_class,
        reason_code,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis,
    })
    .map(Some)
}

pub fn record_finding(
    log: &mut FindingLog,
    resource: &ResourceKey,
    source: &[u8],
    evidence_reference: EvidenceReference,
    report_period: u64,
    observed_at_ms: u64,
    evidence: S3ObjectEvidence,
    check: CheckId,
    rates: TierRates,
    threshold: i128,
) -> Result<Option<DedupOutcome>, FactError> {
    let observation = S3ObjectObservation {
        resource,
        source,
        evidence_reference,
        report_period,
        observed_at_ms,
        evidence,
        check,
    };
    let classification = classify(check, evidence, rates, threshold);
    record_classification(log, &observation, classification)
}
