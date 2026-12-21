use super::{CheckId, Classification, S3ObjectEvidence, TierRates, classify};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, FindingLog, ObservationInput, ReasonCode,
};
use inventory_core::inventory::ResourceKey;

/// Records an eligible policy assessment as a first-class report finding.
/// Missing pricing or evidence remains explicitly unpriced; this adapter never
/// manufactures an amount basis. Non-matching or below-threshold signals do
/// not create a finding.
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
    let classification = classify(check, evidence, rates, threshold);
    if !matches!(
        classification,
        Classification::NotAssessed(_) | Classification::HygieneFlag
    ) {
        return Ok(None);
    }

    let mut scope = Vec::new();
    scope
        .try_reserve_exact(4usize.saturating_add(resource.id.as_str().len()))
        .map_err(|_| FactError::AllocationFailed)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(resource.id.as_str().as_bytes());
    let context = EvidenceContext::known(Eligibility::Eligible, &scope)?;
    let (coverage_class, reason_code) = match classification {
        Classification::NotAssessed(_) => (CoverageClass::NoCoverage, ReasonCode::FieldAbsent),
        Classification::HygieneFlag => (CoverageClass::Fresh, ReasonCode::None),
        Classification::Priced { .. }
        | Classification::BelowThreshold { .. }
        | Classification::NotEligible => {
            unreachable!("non-finding classifications returned above")
        }
    };
    log.record_observation(ObservationInput {
        rule_id: check.rule_id(),
        rule_version: b"2",
        subject_key: resource.id.as_str().as_bytes(),
        evidence_source: source,
        evidence_reference,
        period: report_period,
        context,
        coverage_class,
        reason_code,
        observed_at_ms,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Absent,
    })
    .map(Some)
}
