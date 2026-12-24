use sha2::{Digest, Sha256};

use super::{
    CheckId, CheckResult, Disposition, EconomicEffect, MAX_WS304_OBJECTS, NoEconomicClaimReason,
    NotAssessedReason, ObjectEvidence, QuoteSource, evaluate_check, row_for,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference, FactError,
    FindingLog, ObservationInput, ReasonCode,
};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

pub const WS304_RULE_VERSION: &[u8] = b"2";
const OBSERVED_AT_MS: u64 = 0;
const CONFIDENCE_PERMILLE: u16 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricingEvidenceStatus {
    NotRequired,
    SyntheticFixture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ws304Item {
    subject_id: i128,
    check: CheckId,
    result: CheckResult,
    pricing_evidence: PricingEvidenceStatus,
    evidence: ObjectEvidence,
}

impl Ws304Item {
    pub fn subject_id(&self) -> i128 {
        self.subject_id
    }

    pub fn check(&self) -> CheckId {
        self.check
    }

    pub fn result(&self) -> CheckResult {
        self.result
    }

    pub fn pricing_evidence(&self) -> PricingEvidenceStatus {
        self.pricing_evidence
    }

    pub fn evidence(&self) -> ObjectEvidence {
        self.evidence
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EvaluationError {
    #[error("ws304 has {actual} objects, maximum {max}")]
    TooManyObjects { actual: usize, max: usize },
    #[error("conflicting ws304 evidence for subject {subject_id}")]
    ConflictingEvidence { subject_id: i128 },
    #[error("ws304 evaluation allocation failed")]
    Allocation,
}

pub fn evaluate_ws304(evidence: &[ObjectEvidence]) -> Result<Vec<Ws304Item>, EvaluationError> {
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
    for object in evidence {
        if let Some(previous) = seen
            .iter()
            .find(|item| item.subject_id == object.subject_id)
        {
            if previous != object {
                return Err(EvaluationError::ConflictingEvidence {
                    subject_id: object.subject_id,
                });
            }
            continue;
        }
        seen.push(*object);
        for check in [CheckId::ColdIaObjects, CheckId::ArchiveRetrievalBreakeven] {
            let result = evaluate_check(check, *object);
            if result.disposition == Disposition::NoFinding(super::NoFindingReason::NotEligible) {
                continue;
            }
            let pricing_evidence = match result.economic_effect {
                EconomicEffect::AvoidableSavings {
                    quote_source: QuoteSource::SyntheticFixture,
                    ..
                } => PricingEvidenceStatus::SyntheticFixture,
                EconomicEffect::AvoidableSavings {
                    quote_source: QuoteSource::Catalog,
                    ..
                } => PricingEvidenceStatus::NotRequired,
                EconomicEffect::NoEconomicClaim(_) => PricingEvidenceStatus::NotRequired,
            };
            items.push(Ws304Item {
                subject_id: object.subject_id,
                check,
                result,
                pricing_evidence,
                evidence: *object,
            });
        }
    }
    Ok(items)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsLine {
    pub subject_id: i128,
    pub check: CheckId,
    pub amount_micros: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SavingsPublication {
    pub lines: Vec<SavingsLine>,
    pub total_amount_micros: u64,
}

pub fn publish_ws304_savings(items: &[Ws304Item]) -> SavingsPublication {
    if items.len() > MAX_WS304_OBJECTS * 2 {
        return SavingsPublication::default();
    }
    let mut publication = SavingsPublication::default();
    if publication.lines.try_reserve_exact(items.len()).is_err() {
        return publication;
    }
    for (index, item) in items.iter().enumerate() {
        if let Some(previous) = items.iter().take(index).find(|previous| {
            previous.subject_id() == item.subject_id() && previous.check() == item.check()
        }) {
            if previous != item {
                return SavingsPublication::default();
            }
            continue;
        }
        if let EconomicEffect::AvoidableSavings { amount_micros, .. } =
            item.result().economic_effect
        {
            publication.lines.push(SavingsLine {
                subject_id: item.subject_id(),
                check: item.check(),
                amount_micros,
            });
            let Some(total) = publication.total_amount_micros.checked_add(amount_micros) else {
                return SavingsPublication::default();
            };
            publication.total_amount_micros = total;
        }
    }
    publication
}

fn reference(check: CheckId, evidence: ObjectEvidence, period: u64) -> EvidenceReference {
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory-v2/ws304/v2\0");
    hash.update(check.as_str().as_bytes());
    hash.update(evidence.subject_id.to_le_bytes());
    hash.update([match evidence.storage_class {
        super::StorageClass::Standard => 0,
        super::StorageClass::StandardIa => 1,
        super::StorageClass::OneZoneIa => 2,
        super::StorageClass::GlacierFlexibleRetrieval => 3,
        super::StorageClass::DeepArchive => 4,
    }]);
    hash.update([
        u8::from(evidence.scope_complete),
        u8::from(evidence.retention_locked),
    ]);
    hash.update(period.to_le_bytes());
    for value in [
        evidence.object_age_days.map(u64::from),
        evidence.access_log_days_complete.map(u64::from),
        evidence.accesses_in_window,
        evidence.retrieval_log_days_complete.map(u64::from),
        evidence.retrieval_volume_milligi_b,
        evidence.billed_gib_month_milli,
        evidence.current_rate_micros_per_gib_month,
        evidence.candidate_rate_micros_per_gib_month,
        evidence.retrieval_rate_micros_per_gib,
        evidence.minimum_duration_days.map(u64::from),
        evidence.remaining_minimum_charge_micros,
    ] {
        match value {
            Some(value) => {
                hash.update([1]);
                hash.update(value.to_le_bytes());
            }
            None => hash.update([0]),
        }
    }
    EvidenceReference::from_bytes(hash.finalize().into())
}

fn subject_key(subject_id: i128) -> Vec<u8> {
    let mut key = b"s3-obj-".to_vec();
    key.extend_from_slice(subject_id.to_string().as_bytes());
    key
}

fn envelope_parts(result: CheckResult) -> (CoverageClass, ReasonCode, AmountBasis) {
    match result.disposition {
        Disposition::NotAssessed(NotAssessedReason::MissingDependencyScope)
        | Disposition::NotAssessed(NotAssessedReason::IncompleteAccessLogs { .. })
        | Disposition::NotAssessed(NotAssessedReason::IncompleteRetrievalLogs { .. }) => (
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            AmountBasis::Incremental { usd_micros: 0 },
        ),
        Disposition::NotAssessed(_) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
        Disposition::Finding { .. } => match result.economic_effect {
            EconomicEffect::AvoidableSavings { amount_micros, .. } => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross {
                    usd_micros: amount_micros,
                },
            ),
            EconomicEffect::NoEconomicClaim(_) => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Uncertain { usd_micros: 0 },
            ),
        },
        Disposition::NoFinding(_) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero,
        ),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Ws304IntakeError {
    #[error("ws304 finding log rejected the observation: {0}")]
    Log(#[from] FactError),
    #[error("ws304 intake allocation failed")]
    Allocation,
}

pub fn record_ws304_findings(
    log: &mut FindingLog,
    items: &[Ws304Item],
    period: u64,
    account_scope: &[u8],
) -> Result<(), Ws304IntakeError> {
    let mut keys = Vec::new();
    keys.try_reserve_exact(items.len())
        .map_err(|_| Ws304IntakeError::Allocation)?;
    for item in items {
        keys.push(subject_key(item.subject_id()));
    }
    let mut inputs = Vec::new();
    inputs
        .try_reserve_exact(items.len())
        .map_err(|_| Ws304IntakeError::Allocation)?;
    for (item, key) in items.iter().zip(&keys) {
        let (coverage_class, reason_code, amount_basis) = envelope_parts(item.result());
        inputs.push(ObservationInput {
            rule_id: item.check().as_str().as_bytes(),
            rule_version: WS304_RULE_VERSION,
            subject_key: key,
            evidence_source: row_for(item.check()).aws_source.as_bytes(),
            evidence_reference: reference(item.check(), item.evidence, period),
            period,
            context: EvidenceContext::known(Eligibility::Eligible, account_scope)?,
            coverage_class,
            reason_code,
            observed_at_ms: OBSERVED_AT_MS,
            confidence_permille: if coverage_class == CoverageClass::Unreadable {
                CONFIDENCE_PERMILLE - 1
            } else {
                CONFIDENCE_PERMILLE
            },
            amount_basis,
        });
    }
    log.record_observations_atomic(&inputs)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ws304ReportProjection<'a> {
    pub savings_csv: String,
    pub items: &'a [Ws304Item],
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectionError {
    #[error("ws304 item has no matching report finding")]
    UnboundEvidence,
    #[error("ws304 projection allocation failed")]
    Allocation,
    #[error("savings recommendation input is invalid: {0}")]
    Input(#[from] crate::report::csv::savings::SavingsInputError),
    #[error("savings CSV projection failed: {0}")]
    Savings(#[from] SavingsProjectionError),
}

fn format_amount(amount_micros: u64) -> String {
    let whole = amount_micros / 1_000_000;
    let fraction = amount_micros % 1_000_000;
    format!("{whole}.{fraction:06}")
}

pub fn project_ws304_savings(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    items: &[Ws304Item],
    period: u64,
) -> Result<String, ProjectionError> {
    let mut findings = Vec::<FindingView<'_>>::new();
    findings
        .try_reserve_exact(items.len())
        .map_err(|_| ProjectionError::Allocation)?;
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(items.len())
        .map_err(|_| ProjectionError::Allocation)?;
    for item in items {
        let EconomicEffect::AvoidableSavings { amount_micros, .. } = item.result().economic_effect
        else {
            continue;
        };
        let key = subject_key(item.subject_id());
        let finding = view
            .sections()
            .iter()
            .flat_map(|section| section.findings().iter().copied())
            .find(|finding| {
                finding.finding().rule_id() == item.check().as_str().as_bytes()
                    && finding.finding().subject_key() == key
                    && finding.finding().period() == period
                    && finding.finding().selected_provenance().evidence_reference()
                        == reference(item.check(), item.evidence, period)
            })
            .ok_or(ProjectionError::UnboundEvidence)?;
        findings.push(finding);
        amounts.push(format_amount(amount_micros));
    }
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(findings.len())
        .map_err(|_| ProjectionError::Allocation)?;
    for (finding, amount) in findings.iter().zip(&amounts) {
        recommendations.push(SavingsRecommendationInput::new(
            *finding,
            Some(amount),
            "USD",
            BillingPeriod::Monthly,
        )?);
    }
    if recommendations.is_empty() {
        return Ok(SAVINGS_CSV_HEADER.to_owned());
    }
    Ok(encode_savings_csv(view, safe_report, &recommendations)?)
}

pub fn project_ws304_report<'items>(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    items: &'items [Ws304Item],
    period: u64,
) -> Result<Ws304ReportProjection<'items>, ProjectionError> {
    Ok(Ws304ReportProjection {
        savings_csv: project_ws304_savings(view, safe_report, items, period)?,
        items,
    })
}

pub fn no_economic_claim_reason(item: &Ws304Item) -> Option<NoEconomicClaimReason> {
    match item.result().economic_effect {
        EconomicEffect::NoEconomicClaim(reason) => Some(reason),
        EconomicEffect::AvoidableSavings { .. } => None,
    }
}
