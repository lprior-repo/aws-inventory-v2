//! ws304 consumer boundary: shared FindingLog intake and current-only
//! savings projection through the existing savings CSV consumer.

#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};

#[cfg(not(inventory_verus))]
use super::{
    CheckId, Classification, MAX_WS304_OBJECTS, NotAssessedReason, ObjectEvidence, Remediation,
    ResourceKind, StorageClass, Ws304CoreInput, Ws304Policy, Ws304Rates, classify_ws304_core,
    row_for,
};
#[cfg(not(inventory_verus))]
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference, FindingDisposition,
    FindingLog, MAX_LOG_ENTRIES, MAX_SUBJECT_KEY_BYTES, ObservationInput, ReasonCode,
};
#[cfg(not(inventory_verus))]
use crate::evidence::view::AssessmentView;
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsAmount, SavingsRecommendationInput,
    encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;

/// Classify one object against one check. Kind and dependency scope gate
/// first, then the check's own storage class and evidence decide. The legacy
/// scalar rates are deliberately not accepted as a price quote: they carry no
/// offer, source, region, currency, unit, or effective-date authority.
#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    ev: ObjectEvidence,
    policy: Ws304Policy,
    _rates: Ws304Rates,
) -> Classification {
    let (check_code, storage_class, rate, threshold, lookback) = match check {
        CheckId::ColdIaObjects => (
            0,
            match ev.storage_class {
                StorageClass::Standard => 0,
                StorageClass::StandardIa => 1,
                StorageClass::OneZoneIa => 2,
                StorageClass::GlacierFlexibleRetrieval => 3,
                StorageClass::DeepArchive => 4,
            },
            rates.ia_per_gib_month,
            policy.cold_ia_threshold,
            policy.cold_ia_lookback_days,
        ),
        CheckId::ArchiveRetrievalBreakeven => (
            1,
            match ev.storage_class {
                StorageClass::Standard => 0,
                StorageClass::StandardIa => 1,
                StorageClass::OneZoneIa => 2,
                StorageClass::GlacierFlexibleRetrieval => 3,
                StorageClass::DeepArchive => 4,
            },
            rates.archive_per_gib_month,
            policy.archive_break_even_threshold,
            policy.archive_lookback_days,
        ),
    };
    let core = classify_ws304_core(Ws304CoreInput {
        check: check_code,
        resource_kind: match ev.resource_kind {
            ResourceKind::Object => 0,
            ResourceKind::Bucket => 1,
            ResourceKind::MultipartUpload => 2,
        },
        storage_class,
        scope_complete: ev.scope_complete,
        stored_gib: ev.stored_gib,
        access_days: ev.last_accessed_days_ago,
        retrieval_cost_hundredths_month: ev.retrieval_cost_month,
        // A caller-supplied scalar is not a catalog-resolved price. Until this
        // boundary receives a typed quote bound to source, offer, scope,
        // currency, unit and effective date, the component is not assessable.
        rate_hundredths_per_gib_month: None,
        threshold_hundredths_month: threshold,
        lookback_days: lookback,
        retention_locked: ev.retention_locked,
    });
    match core.decision {
        0 => Classification::NotEligible,
        1 => Classification::NotAssessed(match core.reason {
            1 => NotAssessedReason::InvalidQuantity,
            2 => NotAssessedReason::InvalidRate,
            3 => NotAssessedReason::InvalidPolicy,
            4 => NotAssessedReason::MissingQuantity,
            5 => NotAssessedReason::MissingRate,
            6 => NotAssessedReason::MissingObservation,
            7 => NotAssessedReason::MissingRetrievalCost,
            8 => NotAssessedReason::MissingDependencyScope,
            _ => NotAssessedReason::ArithmeticOverflow,
        }),
        2 => Classification::BelowThreshold {
            monthly_cost: core.component_hundredths_month,
        },
        3 => Classification::Priced {
            monthly_savings: core.component_hundredths_month,
            remediation: match core.remediation {
                1 => Some(Remediation::DeleteObject),
                2 => Some(Remediation::RestoreAndDelete),
                _ => None,
            },
        },
        _ => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

/// One evaluated item: subject, check ID and its isolated disposition.
/// Why a potential price could not be used at the consumer boundary.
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

/// Evaluate every object against both IDs, emitting at most one item per
/// (subject, check): duplicate evidence for the same subject collapses to its
/// first occurrence, so double counting cannot arise from repeated observation.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EvaluationError {
    #[error("ws304 has {actual} objects, maximum {max}")]
    TooManyObjects { actual: usize, max: usize },
    #[error("ws304 evaluation allocation failed")]
    Allocation,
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
    let mut seen = Vec::new();
    seen.try_reserve_exact(capacity)
        .map_err(|_| EvaluationError::Allocation)?;
    for ev in evidence {
        for check in [CheckId::ColdIaObjects, CheckId::ArchiveRetrievalBreakeven] {
            let key = (ev.subject_id, check);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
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

/// One priced savings line emitted by the consuming boundary.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsLine {
    pub subject_id: i128,
    pub check: CheckId,
    pub monthly_savings: i128,
}

/// Observable result of the consuming boundary: priced lines and their total.
/// Empty when no item is priced, so a rejected/not-assessed evaluation never
/// carries a stale or partial publication.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SavingsPublication {
    pub lines: Vec<SavingsLine>,
    pub total_monthly_savings: i128,
}

/// Consuming boundary: publish only priced components. Any non-priced item
/// contributes nothing; an overflowing total fails closed to an empty
/// publication rather than publishing a partial sum.
#[cfg(not(inventory_verus))]
pub fn publish_ws304_savings(items: &[Ws304Item]) -> SavingsPublication {
    if items.len() > MAX_WS304_OBJECTS * 2 {
        return SavingsPublication::default();
    }
    let mut lines = Vec::new();
    if lines.try_reserve_exact(items.len()).is_err() {
        return SavingsPublication::default();
    }
    let mut total: i128 = 0;
    for (index, item) in items.iter().enumerate() {
        if items
            .iter()
            .take(index)
            .any(|previous| previous.subject_id == item.subject_id && previous.check == item.check)
        {
            continue;
        }
        if item.pricing_evidence != PricingEvidenceStatus::NotRequired {
            continue;
        }
        let monthly_savings = match item.classification {
            Classification::Priced {
                monthly_savings, ..
            } => monthly_savings,
            _ => continue,
        };
        if monthly_savings <= 0 {
            return SavingsPublication::default();
        }
        let next = match total.checked_add(monthly_savings) {
            Some(next) => next,
            None => return SavingsPublication::default(),
        };
        total = next;
        lines.push(SavingsLine {
            subject_id: item.subject_id,
            check: item.check,
            monthly_savings,
        });
    }
    SavingsPublication {
        lines,
        total_monthly_savings: total,
    }
}

/// Observation-time budget for the current-only savings rule: one finding
/// per (check, subject) is recorded against the current period only; a priced
/// component is never back-dated and unknown evidence is never recast as zero.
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
        error("ws304 priced component does not fit the evidence currency range")
    )]
    EvidenceAmountOutOfRange { savings: i128 },
    #[cfg_attr(
        not(inventory_verus),
        error("ws304 priced component has no recorded finding for this period")
    )]
    UnboundItem,
    #[cfg_attr(
        not(inventory_verus),
        error("ws304 priced component does not bind to a savings recommendation")
    )]
    Unbindable,
    #[cfg_attr(
        not(inventory_verus),
        error("ws304 priced component {savings} does not render as a bounded savings amount")
    )]
    UnrenderableAmount { savings: i128 },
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
            ws304_envelope_parts(item.classification)?;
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

/// Envelope parts for one classification: only a priced outcome receives
/// typed priced, fresh, reason-none, gross-basis evidence. Below-threshold is
/// fresh, reason-none and absent-basis with its actual disposition; every
/// other outcome retains its existing unspecified evidence semantics.
#[cfg(not(inventory_verus))]
fn ws304_envelope_parts(
    classification: Classification,
) -> Result<
    (CoverageClass, ReasonCode, AmountBasis, FindingDisposition),
    Ws304IntakeError,
> {
    let parts = match classification {
        Classification::Priced {
            monthly_savings, ..
        } => (
            CoverageClass::Fresh,
            ReasonCode::None,
            ws304_gross_basis(monthly_savings)?,
            FindingDisposition::Priced,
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
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Absent,
            FindingDisposition::BelowThreshold,
        ),
        Classification::NotAssessed(_) | Classification::NotEligible => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            FindingDisposition::Unspecified,
        ),
    };
    Ok(parts)
}

#[cfg(not(inventory_verus))]
fn ws304_gross_basis(amount: i128) -> Result<AmountBasis, Ws304IntakeError> {
    let usd_micros = amount
        .checked_mul(10_000)
        .and_then(|value| u64::try_from(value).ok())
        .ok_or(Ws304IntakeError::EvidenceAmountOutOfRange { savings: amount })?;
    Ok(AmountBasis::Gross { usd_micros })
}

/// Format a priced i128 component as a bounded decimal amount: the component
/// is USD hundredths/month, rendered as `whole.fraction` USD/month with exactly
/// two fractional digits; finding evidence stores the equivalent USD micros
/// (one hundredth = 10,000 micros). Non-positive components never reach a
/// recommendation and the text is always SavingsAmount-valid.
#[cfg(not(inventory_verus))]
fn ws304_amount_text(monthly_savings: i128) -> Result<Option<String>, Ws304IntakeError> {
    if monthly_savings <= 0 {
        return Ok(None);
    }
    let whole = monthly_savings
        .checked_div(100)
        .ok_or(Ws304IntakeError::UnrenderableAmount {
            savings: monthly_savings,
        })?;
    let fraction =
        monthly_savings
            .checked_rem_euclid(100)
            .ok_or(Ws304IntakeError::UnrenderableAmount {
                savings: monthly_savings,
            })?;
    let mut text = String::new();
    text.try_reserve_exact(64)
        .map_err(|_| Ws304IntakeError::Allocation)?;
    std::fmt::Write::write_fmt(&mut text, format_args!("{whole}.{fraction:02}"))
        .map_err(|_| Ws304IntakeError::Allocation)?;
    if SavingsAmount::new(&text).is_err() {
        return Ok(None);
    }
    Ok(Some(text))
}

/// Priced findings for the current period, in evaluation order. Each priced
/// item becomes one recommendation bound to a same-period Gross basis equal
/// to exactly the priced hundredths converted to USD micros, never an Absent basis.
/// [`record_ws304_findings`] for the same (check, subject) key and period.
#[cfg(not(inventory_verus))]
fn ws304_recommendations<'a, 'data>(
    view: &'a AssessmentView<'data>,
    items: &[Ws304Item],
    amounts: &'a [Option<String>],
    period: u64,
) -> Result<Vec<SavingsRecommendationInput<'a>>, Ws304IntakeError>
where
    'data: 'a,
{
    let priced_count = items
        .iter()
        .filter(|item| matches!(item.classification, Classification::Priced { .. }))
        .count();
    if priced_count > MAX_SAVINGS_RECOMMENDATIONS || amounts.len() != items.len() {
        return Err(Ws304IntakeError::Allocation);
    }
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(priced_count)
        .map_err(|_| Ws304IntakeError::Allocation)?;
    for (item, amount_text) in items.iter().zip(amounts) {
        let Classification::Priced {
            monthly_savings, ..
        } = item.classification
        else {
            continue;
        };
        let Some(amount) = amount_text.as_deref() else {
            return Err(Ws304IntakeError::UnrenderableAmount {
                savings: monthly_savings,
            });
        };
        let subject_key = ws304_subject_key(item.subject_id)?;
        let finding = view
            .findings()
            .find(|view_finding| {
                view_finding.finding().rule_id() == item.check.as_str().as_bytes()
                    && view_finding.finding().subject_key() == subject_key.as_slice()
                    && view_finding.finding().period() == period
            })
            .ok_or(Ws304IntakeError::UnboundItem)?;
        let expected_usd_micros = monthly_savings
            .checked_mul(10_000)
            .and_then(|value| u64::try_from(value).ok())
            .ok_or(Ws304IntakeError::EvidenceAmountOutOfRange {
                savings: monthly_savings,
            })?;
        if finding.finding().envelope().disposition() != FindingDisposition::Priced
            || finding.coverage_class() != CoverageClass::Fresh
            || finding.finding().envelope().reason_code() != ReasonCode::None
            || finding.amount_basis()
                != (AmountBasis::Gross {
                    usd_micros: expected_usd_micros,
                })
        {
            return Err(Ws304IntakeError::UnboundItem);
        }
        let recommendation =
            SavingsRecommendationInput::new(finding, Some(amount), "USD", BillingPeriod::Monthly)
                .map_err(|_| Ws304IntakeError::Unbindable)?;
        recommendations.push(recommendation);
    }
    Ok(recommendations)
}

/// Project the current-only savings CSV through the existing consumer
/// ([`encode_savings_csv`]): priced components only, bound to the exact
/// stable finding identity and period, redacted with the share-safe report.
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
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(items.len())
        .map_err(|_| Ws304IntakeError::Allocation)?;
    for item in items {
        amounts.push(match item.classification {
            Classification::Priced {
                monthly_savings, ..
            } => Some(ws304_amount_text(monthly_savings)?.ok_or(
                Ws304IntakeError::UnrenderableAmount {
                    savings: monthly_savings,
                },
            )?),
            _ => None,
        });
    }
    let recommendations = ws304_recommendations(view, items, &amounts, period)?;
    encode_savings_csv(view, safe_report, &recommendations)
        .map_err(|_| Ws304IntakeError::Unbindable)
}
