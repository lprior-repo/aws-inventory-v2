//! ws304 consumer boundary: shared FindingLog intake and current-only
//! savings projection through the existing savings CSV consumer.

#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};

#[cfg(not(inventory_verus))]
use super::{
    CheckId, Classification, MAX_WS304_OBJECTS, NotAssessedReason, ObjectEvidence, Ws304Policy,
    Ws304Rates, classify_ws304_core, row_for, ws304_classification_from_core,
    ws304_consumer_core_input,
};
#[cfg(not(inventory_verus))]
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference,
    FindingDisposition, FindingLog, MAX_LOG_ENTRIES, MAX_SUBJECT_KEY_BYTES, ObservationInput,
    ReasonCode,
};
#[cfg(not(inventory_verus))]
use crate::evidence::view::AssessmentView;
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;

/// Classify one object against one check. Kind and dependency scope gate
/// first, then the check's own storage class and evidence decide. The legacy
/// scalar rates are deliberately ignored: they carry no source, scope,
/// currency, billing unit, or effective-date authority.
#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    ev: ObjectEvidence,
    policy: Ws304Policy,
    _rates: Ws304Rates,
) -> Classification {
    let input = ws304_consumer_core_input(check, ev, policy);
    ws304_classification_from_core(classify_ws304_core(input))
}

/// Why no authoritative price could be recorded for an eligible candidate.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricingUnavailableReason {
    /// Caller-supplied scalar rates are not bound to an indexed offer, source,
    /// region, currency, billing unit, or effective date.
    NoAuthoritativeCatalogQuote,
}

/// Status of the price evidence associated with an evaluated item.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricingEvidenceStatus {
    NotRequired,
    Unavailable(PricingUnavailableReason),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Item {
    pub subject_id: i128,
    pub check: CheckId,
    pub classification: Classification,
    pricing_evidence: PricingEvidenceStatus,
}

#[cfg(all(test, not(inventory_verus)))]
impl Ws304Item {
    pub(super) const fn test_item(
        subject_id: i128,
        check: CheckId,
        classification: Classification,
    ) -> Self {
        Self {
            subject_id,
            check,
            classification,
            pricing_evidence: PricingEvidenceStatus::Unavailable(
                PricingUnavailableReason::NoAuthoritativeCatalogQuote,
            ),
        }
    }
}

#[cfg(not(inventory_verus))]
impl Ws304Item {
    pub const fn classification(self) -> Classification {
        self.classification
    }

    pub const fn pricing_evidence(self) -> PricingEvidenceStatus {
        self.pricing_evidence
    }
}

/// Evaluate every object against both IDs. Exact duplicate records collapse;
/// conflicting records sharing an ID are rejected independent of input order,
/// so a stale first record cannot discard valid or conflicting evidence.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EvaluationError {
    #[error("ws304 has {actual} objects, maximum {max}")]
    TooManyObjects { actual: usize, max: usize },
    #[error("ws304 evaluation allocation failed")]
    Allocation,
    #[error("conflicting ws304 evidence for subject {subject_id}")]
    ConflictingEvidence { subject_id: i128 },
}

#[cfg(not(inventory_verus))]
pub fn evaluate_ws304(
    evidence: &[ObjectEvidence],
    policy: &Ws304Policy,
    rates: &Ws304Rates,
) -> Result<Vec<Ws304Item>, EvaluationError> {
    if evidence.len() > MAX_WS304_OBJECTS {
        return Err(EvaluationError::TooManyObjects {
            actual: evidence.len(),
            max: MAX_WS304_OBJECTS,
        });
    }
    let capacity = evidence
        .len()
        .checked_mul(2)
        .ok_or(EvaluationError::Allocation)?;
    let mut items = Vec::new();
    items
        .try_reserve_exact(capacity)
        .map_err(|_| EvaluationError::Allocation)?;
    let mut seen = Vec::<ObjectEvidence>::new();
    seen.try_reserve_exact(evidence.len())
        .map_err(|_| EvaluationError::Allocation)?;
    for ev in evidence {
        if let Some(index) = seen
            .iter()
            .position(|previous| previous.subject_id == ev.subject_id)
        {
            if seen.get(index) != Some(ev) {
                return Err(EvaluationError::ConflictingEvidence {
                    subject_id: ev.subject_id,
                });
            }
            continue;
        }
        seen.push(*ev);
        for check in [CheckId::ColdIaObjects, CheckId::ArchiveRetrievalBreakeven] {
            let classification = classify(check, *ev, *policy, *rates);
            items.push(Ws304Item {
                subject_id: ev.subject_id,
                check,
                classification,
                pricing_evidence: match classification {
                    Classification::NotAssessed(NotAssessedReason::MissingRate) => {
                        PricingEvidenceStatus::Unavailable(
                            PricingUnavailableReason::NoAuthoritativeCatalogQuote,
                        )
                    }
                    _ => PricingEvidenceStatus::NotRequired,
                },
            });
        }
    }
    Ok(items)
}

/// One savings line emitted by the consuming boundary; this classifier emits none.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsLine {
    pub subject_id: i128,
    pub check: CheckId,
    pub monthly_savings: i128,
}

/// Observable result of the consuming boundary: published lines and their total.
/// This classifier has no authoritative price, so its publication is empty.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SavingsPublication {
    pub lines: Vec<SavingsLine>,
    pub total_monthly_savings: i128,
}

/// Consuming boundary for savings publication. This classifier accepts no
/// authoritative offer quote, so every input yields an empty result.
#[cfg(not(inventory_verus))]
pub fn publish_ws304_savings(_items: &[Ws304Item]) -> SavingsPublication {
    // This slice has no authoritative S3 offer quote. Even a malformed or
    // duplicated candidate cannot become a priced publication here.
    SavingsPublication::default()
}

/// Observation-time budget for the current-only savings rule: one finding
/// per (check, subject) is recorded against the current period only; unknown
/// evidence is never recast as zero.
pub const WS304_RULE_VERSION: &[u8] = b"1";

/// Deterministic evidence reference for one (check, subject) pair: the check
/// ID, subject identity and current period are hashed into a 32-byte
/// reference so the same observation always binds to the same evidence.
#[cfg(not(inventory_verus))]
fn ws304_evidence_reference(check: CheckId, subject_id: i128, period: u64) -> EvidenceReference {
    let mut hasher = Sha256::new();
    hasher.update(b"aws-inventory-v2/ws304-observation/v1\0");
    hasher.update(check.as_str().as_bytes());
    hasher.update(subject_id.to_le_bytes());
    hasher.update(period.to_le_bytes());
    EvidenceReference::from_bytes(hasher.finalize().into())
}

/// Stable subject key: the subject identity rendered as decimal digits, so the
/// same object keeps the same key across periods.
#[cfg(not(inventory_verus))]
fn ws304_subject_key(subject_id: i128) -> Result<Vec<u8>, Ws304IntakeError> {
    let text = subject_id.to_string();
    let key_len =
        b"s3-obj-"
            .len()
            .checked_add(text.len())
            .ok_or(Ws304IntakeError::SubjectTooLong {
                len: usize::MAX,
                max: MAX_SUBJECT_KEY_BYTES,
            })?;
    let mut key = Vec::new();
    key.try_reserve_exact(key_len)
        .map_err(|_| Ws304IntakeError::Allocation)?;
    key.extend_from_slice(b"s3-obj-");
    key.extend_from_slice(text.as_bytes());
    if key.len() > MAX_SUBJECT_KEY_BYTES {
        return Err(Ws304IntakeError::SubjectTooLong {
            len: key.len(),
            max: MAX_SUBJECT_KEY_BYTES,
        });
    }
    Ok(key)
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ws304IntakeError {
    #[cfg_attr(
        not(inventory_verus),
        error("ws304 finding log rejected the observation: {0}")
    )]
    Log(#[cfg_attr(not(inventory_verus), source)] crate::evidence::fact::FactError),
    #[cfg_attr(
        not(inventory_verus),
        error("ws304 subject key has {len} bytes, max {max}")
    )]
    SubjectTooLong { len: usize, max: usize },
    #[cfg_attr(not(inventory_verus), error("ws304 finding log allocation failed"))]
    Allocation,
    #[cfg_attr(
        not(inventory_verus),
        error("ws304 report evidence is not bound to the requested period and report")
    )]
    UnboundReportEvidence,
}

#[cfg(not(inventory_verus))]
const fn intake_error(error: crate::evidence::fact::FactError) -> Ws304IntakeError {
    Ws304IntakeError::Log(error)
}

/// Record each evaluated item as a finding at the CURRENT period. Every
/// classification — priced, below-threshold, not-assessed or not-eligible —
/// is recorded as an observation on its own (check, subject) key with the
/// reason the check carries; nothing is silently dropped and no classification
/// is ever recast as another. Duplicate evidence for the same key collapses to
/// one finding.
#[cfg(not(inventory_verus))]
pub fn record_ws304_findings(
    log: &mut FindingLog,
    items: &[Ws304Item],
    period: u64,
    account_scope: &[u8],
) -> Result<(), Ws304IntakeError> {
    if items.len() > MAX_LOG_ENTRIES {
        return Err(Ws304IntakeError::Log(
            crate::evidence::fact::FactError::LogFull {
                capacity: MAX_LOG_ENTRIES,
            },
        ));
    }
    for item in items {
        let subject_key = ws304_subject_key(item.subject_id)?;
        let (coverage, reason, amount_basis, disposition) =
            ws304_envelope_parts(item.classification);
        let input = ObservationInput {
            rule_id: item.check.as_str().as_bytes(),
            rule_version: WS304_RULE_VERSION,
            subject_key: &subject_key,
            evidence_source: row_for(item.check).aws_source.as_bytes(),
            evidence_reference: ws304_evidence_reference(item.check, item.subject_id, period),
            period,
            context: EvidenceContext::known(Eligibility::Eligible, account_scope)
                .map_err(intake_error)?,
            coverage_class: coverage,
            reason_code: reason,
            observed_at_ms: WS304_OBSERVED_AT_MS,
            confidence_permille: if coverage == CoverageClass::Unreadable {
                WS304_CONFIDENCE_PERMILLE - 1
            } else {
                WS304_CONFIDENCE_PERMILLE
            },
            amount_basis,
        };
        log.record_observation_with_disposition(input, disposition)
            .map_err(intake_error)?;
    }
    Ok(())
}

#[cfg(not(inventory_verus))]
pub(crate) const WS304_OBSERVED_AT_MS: u64 = 0;
#[cfg(not(inventory_verus))]
const WS304_CONFIDENCE_PERMILLE: u16 = 1000;

/// Envelope parts preserve the existing typed evidence semantics for candidate,
/// incomplete, invalid and excluded outcomes. Prices are never synthesized.
#[cfg(not(inventory_verus))]
fn ws304_envelope_parts(
    classification: Classification,
) -> (CoverageClass, ReasonCode, AmountBasis, FindingDisposition) {
    match classification {
        Classification::Priced { .. } => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            FindingDisposition::Unspecified,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope) => (
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Absent,
            FindingDisposition::Unspecified,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        | Classification::NotAssessed(NotAssessedReason::InvalidRate)
        | Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        | Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow) => (
            CoverageClass::Unreadable,
            ReasonCode::SourceUnreadable,
            AmountBasis::Absent,
            FindingDisposition::Unspecified,
        ),
        Classification::BelowThreshold { .. } => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            FindingDisposition::Unspecified,
        ),
        Classification::NotAssessed(_) | Classification::NotEligible => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            FindingDisposition::Unspecified,
        ),
    }
}

/// Report-facing result retains typed pricing unavailability alongside the
/// unchanged savings CSV, which must not encode an unavailable price as zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ws304ReportProjection<'a> {
    pub savings_csv: String,
    pub items: &'a [Ws304Item],
}

#[cfg(not(inventory_verus))]
pub fn project_ws304_report<'items>(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    items: &'items [Ws304Item],
    period: u64,
) -> Result<Ws304ReportProjection<'items>, Ws304IntakeError> {
    let savings_csv = project_ws304_savings(view, safe_report, items, period)?;
    Ok(Ws304ReportProjection { savings_csv, items })
}

#[cfg(not(inventory_verus))]
const WS304_MAX_REPORT_FINDINGS: usize =
    crate::evidence::view::MAX_FINDINGS * crate::evidence::view::MAX_SECTIONS * 2;

#[cfg(not(inventory_verus))]
fn bind_report_items(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    items: &[Ws304Item],
    period: u64,
) -> Result<(), Ws304IntakeError> {
    if items.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(Ws304IntakeError::Allocation);
    }
    if view
        .sections()
        .iter()
        .chain(view.historical_sections())
        .flat_map(|section| section.findings().iter())
        .nth(WS304_MAX_REPORT_FINDINGS)
        .is_some()
        || safe_report
            .findings()
            .nth(WS304_MAX_REPORT_FINDINGS)
            .is_some()
    {
        return Err(Ws304IntakeError::UnboundReportEvidence);
    }

    for (item_index, item) in items.iter().enumerate() {
        if items.get(..item_index).is_some_and(|prior_items| {
            prior_items
                .iter()
                .any(|prior| prior.subject_id == item.subject_id && prior.check == item.check)
        }) {
            return Err(Ws304IntakeError::UnboundReportEvidence);
        }
        let subject_key = ws304_subject_key(item.subject_id)?;
        let mut matches = view
            .sections()
            .iter()
            .chain(view.historical_sections())
            .flat_map(|section| section.findings().iter().copied())
            .take(WS304_MAX_REPORT_FINDINGS)
            .enumerate()
            .filter(|(_, finding)| {
                finding.finding().rule_id() == item.check.as_str().as_bytes()
                    && finding.finding().subject_key() == subject_key
                    && finding.finding().period() == period
            });
        let (ordinal, finding) = matches
            .next()
            .ok_or(Ws304IntakeError::UnboundReportEvidence)?;
        if matches.next().is_some() {
            return Err(Ws304IntakeError::UnboundReportEvidence);
        }
        let (coverage, reason, amount_basis, _) = ws304_envelope_parts(item.classification);
        let envelope = finding.finding().envelope();
        if envelope.coverage_class() != coverage
            || envelope.reason_code() != reason
            || envelope.amount_basis() != amount_basis
        {
            return Err(Ws304IntakeError::UnboundReportEvidence);
        }
        let report_ordinal =
            u32::try_from(ordinal).map_err(|_| Ws304IntakeError::UnboundReportEvidence)?;
        if !safe_report.finding_matches(
            report_ordinal,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        ) {
            return Err(Ws304IntakeError::UnboundReportEvidence);
        }
        let redacted_identity = safe_report.applied_redactions().category_mask() != 0;
        let safe_finding = safe_report
            .findings()
            .take(WS304_MAX_REPORT_FINDINGS)
            .nth(ordinal)
            .ok_or(Ws304IntakeError::UnboundReportEvidence)?;
        let safe_rule_matches = safe_finding
            .rule_id()
            .and_then(serde_json::Value::as_array)
            .is_some_and(|bytes| {
                bytes.len() == item.check.as_str().len()
                    && bytes
                        .iter()
                        .zip(item.check.as_str().as_bytes())
                        .all(|(actual, expected)| actual.as_u64() == Some(u64::from(*expected)))
            });
        if safe_finding.period() != Some(period)
            || !safe_rule_matches
            || !safe_finding.resource_matches(finding.resource())
            || (redacted_identity && safe_finding.report_local_id() != Some(report_ordinal))
            || (!redacted_identity && safe_finding.report_local_id().is_some())
        {
            return Err(Ws304IntakeError::UnboundReportEvidence);
        }
        if finding.finding().subject_key() != subject_key
            || finding.resource().id.as_str().as_bytes() != subject_key
        {
            return Err(Ws304IntakeError::UnboundReportEvidence);
        }
    }
    Ok(())
}

#[cfg(not(inventory_verus))]
pub fn project_ws304_savings(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    items: &[Ws304Item],
    period: u64,
) -> Result<String, Ws304IntakeError> {
    if items.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(Ws304IntakeError::Allocation);
    }
    bind_report_items(view, safe_report, items, period)?;
    if items
        .iter()
        .any(|item| matches!(item.classification, Classification::Priced { .. }))
    {
        return Err(Ws304IntakeError::Allocation);
    }
    Ok(SAVINGS_CSV_HEADER.to_owned())
}
