//! Production-facing savings projection for wcontainers07: builds an
//! [`inventory-assessment`] savings recommendation from a wcontainers07
//! classification and a finding view, without fabricating prices.
//!
//! The projection never invents a price: only a [`Classification::Priced`]
//! carries an amount string. Priced claims are bound to USD/monthly units;
//! everything else yields an amountless recommendation that renders with
//! `unknown` coverage.

use super::{
    CheckId, ClassRates, Classification, NotAssessedReason, ThresholdConfig, UnpricedReason, policy,
};

use crate::evidence::fact::{AmountBasis, NextAction};
use crate::evidence::view::FindingView;
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use inventory_core::inventory::ResourceKey;
use inventory_core::record::RecordRead;

/// One classifier result bound to its stable finding subject for batch projection.
#[derive(Clone, Copy, Debug)]
pub struct SavingsAssessment<'a> {
    pub check: CheckId,
    pub finding: FindingView<'a>,
    pub classification: Classification,
    pub amount: Option<&'a str>,
}

/// A current inventory observation bound to its report finding for batch
/// classification and projection.
#[derive(Clone, Copy)]
pub struct InventorySavingsAssessment<'a> {
    pub check: CheckId,
    pub resource: &'a ResourceKey,
    pub record: &'a (dyn RecordRead + 'a),
    pub fields: super::inventory::InventoryFields,
    pub rates: ClassRates,
    pub config: ThresholdConfig,
    pub finding: FindingView<'a>,
    pub amount: Option<&'a str>,
}

/// One validated assessment preserves its policy decision next to the
/// canonical report input, so amountless reasons are not erased at projection.
#[derive(Clone, Copy, Debug)]
pub struct ProjectedSavingsAssessment<'a> {
    classification: Classification,
    recommendation: SavingsRecommendationInput<'a>,
}

impl<'a> ProjectedSavingsAssessment<'a> {
    pub fn classification(&self) -> Classification {
        self.classification
    }

    pub fn recommendation(&self) -> SavingsRecommendationInput<'a> {
        self.recommendation
    }
}

/// Bind observed inventory to its policy result and the existing savings
/// recommendation boundary in one production-callable operation.
///
/// `amount` is still validated against the classifier result and finding; a
/// caller cannot supply an unsupported price or attach another resource's
/// observation to the finding.
pub fn project_inventory_savings<'a>(
    check: CheckId,
    resource: &ResourceKey,
    record: &(impl RecordRead + ?Sized),
    fields: super::inventory::InventoryFields,
    rates: ClassRates,
    config: ThresholdConfig,
    finding: FindingView<'a>,
    amount: Option<&'a str>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<(Classification, SavingsRecommendationInput<'a>), InventorySavingsProjectionError> {
    if resource != finding.resource() {
        return Err(InventorySavingsProjectionError::ResourceMismatch);
    }
    let evidence = super::inventory::evidence_from_inventory(check, resource, record, fields)?;
    let classification = super::classify(check, evidence, rates, config);
    let recommendation = project_savings_recommendation_validated(
        check,
        finding,
        &classification,
        amount,
        currency,
        billing_period,
    )?;
    Ok((classification, recommendation))
}

/// Error preserving whether the observation adapter or report boundary rejected input.
#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub enum InventorySavingsProjectionError {
    #[error("inventory evidence was invalid")]
    Inventory(#[from] super::inventory::InventoryEvidenceError),
    #[error("finding does not describe the observed inventory resource")]
    ResourceMismatch,
    #[error("savings recommendation projection rejected the policy result")]
    Projection(#[from] SavingsProjectionError),
}

/// Project one policy classification beside each canonical recommendation,
/// unique by finding scope, check, and stable subject. Exact duplicates are
/// idempotent; contradictory evidence fails closed.
pub fn project_unique_assessments<'a>(
    assessments: &[SavingsAssessment<'a>],
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<Vec<ProjectedSavingsAssessment<'a>>, SavingsBatchProjectionError> {
    let max = crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;
    if assessments.len() > max {
        return Err(SavingsBatchProjectionError::TooManyAssessments {
            actual: assessments.len(),
            max,
        });
    }
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(assessments.len())
        .map_err(|_| SavingsBatchProjectionError::Allocation)?;
    for (index, assessment) in assessments.iter().enumerate() {
        if assessment.classification == Classification::Unpriced(UnpricedReason::NoDirectCharge) {
            return Err(SavingsBatchProjectionError::InventoryEvidenceRequired);
        }
        let duplicate = assessments
            .get(..index)
            .unwrap_or_default()
            .iter()
            .find(|prior| {
                prior.check == assessment.check
                    && same_finding_subject(prior.finding, assessment.finding)
            });
        if let Some(prior) = duplicate {
            if prior.classification != assessment.classification
                || prior.amount != assessment.amount
                || prior.finding.finding() != assessment.finding.finding()
                || prior.finding.rank() != assessment.finding.rank()
            {
                return Err(SavingsBatchProjectionError::ConflictingEvidence);
            }
            continue;
        }
        recommendations.push(ProjectedSavingsAssessment {
            classification: assessment.classification,
            recommendation: project_savings_recommendation(
                assessment.check,
                assessment.finding,
                &assessment.classification,
                assessment.amount,
                currency,
                billing_period,
            )
            .map_err(SavingsBatchProjectionError::Projection)?,
        });
    }
    Ok(recommendations)
}

/// Project a bounded inventory batch from freshly decoded records. Exact
/// duplicates are idempotent only when their current evidence and decision
/// match; contradictory observations fail closed.
pub fn project_unique_inventory_assessments<'a>(
    assessments: &[InventorySavingsAssessment<'a>],
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<Vec<ProjectedSavingsAssessment<'a>>, SavingsBatchProjectionError> {
    let max = crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;
    if assessments.len() > max {
        return Err(SavingsBatchProjectionError::TooManyAssessments {
            actual: assessments.len(),
            max,
        });
    }
    let mut projected = Vec::new();
    projected
        .try_reserve_exact(assessments.len())
        .map_err(|_| SavingsBatchProjectionError::Allocation)?;
    for (index, assessment) in assessments.iter().enumerate() {
        let (classification, recommendation, evidence) =
            inventory_projection(assessment, currency, billing_period)?;
        let duplicate = assessments
            .get(..index)
            .unwrap_or_default()
            .iter()
            .find(|prior| {
                prior.check == assessment.check
                    && same_finding_subject(prior.finding, assessment.finding)
            });
        if let Some(prior) = duplicate {
            let (prior_classification, prior_recommendation, prior_evidence) =
                inventory_projection(prior, currency, billing_period)?;
            if prior_classification != classification
                || prior_evidence != evidence
                || prior.rates != assessment.rates
                || prior.config != assessment.config
                || prior.amount != assessment.amount
                || prior_recommendation.currency() != recommendation.currency()
                || prior_recommendation.billing_period() != recommendation.billing_period()
                || prior.finding.finding() != assessment.finding.finding()
                || prior.finding.rank() != assessment.finding.rank()
            {
                return Err(SavingsBatchProjectionError::ConflictingEvidence);
            }
            continue;
        }
        projected.push(ProjectedSavingsAssessment {
            classification,
            recommendation,
        });
    }
    Ok(projected)
}

fn inventory_projection<'a>(
    assessment: &InventorySavingsAssessment<'a>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<
    (
        Classification,
        SavingsRecommendationInput<'a>,
        super::SubjectEvidence,
    ),
    SavingsBatchProjectionError,
> {
    if assessment.resource != assessment.finding.resource() {
        return Err(SavingsBatchProjectionError::Inventory(
            InventorySavingsProjectionError::ResourceMismatch,
        ));
    }
    let evidence = super::inventory::evidence_from_inventory(
        assessment.check,
        assessment.resource,
        assessment.record,
        assessment.fields,
    )
    .map_err(InventorySavingsProjectionError::Inventory)
    .map_err(SavingsBatchProjectionError::Inventory)?;
    let classification = super::classify(
        assessment.check,
        evidence,
        assessment.rates,
        assessment.config,
    );
    let recommendation = project_savings_recommendation_validated(
        assessment.check,
        assessment.finding,
        &classification,
        assessment.amount,
        currency,
        billing_period,
    )
    .map_err(SavingsProjectionError::from)
    .map_err(SavingsBatchProjectionError::Projection)?;
    Ok((classification, recommendation, evidence))
}

/// Produce canonical CSV rows from typed policy results at the report boundary.
pub fn csv_recommendations<'a>(
    projected: &[ProjectedSavingsAssessment<'a>],
) -> Result<Vec<SavingsRecommendationInput<'a>>, SavingsBatchProjectionError> {
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(projected.len())
        .map_err(|_| SavingsBatchProjectionError::Allocation)?;
    recommendations.extend(projected.iter().map(|assessment| assessment.recommendation));
    Ok(recommendations)
}

fn same_finding_subject(left: FindingView<'_>, right: FindingView<'_>) -> bool {
    let left_finding = left.finding();
    let right_finding = right.finding();
    if left_finding.rule_id() != right_finding.rule_id()
        || left_finding.subject_key() != right_finding.subject_key()
        || left.resource() != right.resource()
    {
        return false;
    }
    // Unknown scopes are equal only for deduplication. Projection still
    // withholds amounts for classifications that do not carry a savings claim.
    match (
        left_finding.selected_context().scope(),
        right_finding.selected_context().scope(),
    ) {
        (
            crate::evidence::fact::ResourceScope::Known(left),
            crate::evidence::fact::ResourceScope::Known(right),
        ) => left == right,
        (
            crate::evidence::fact::ResourceScope::Unknown,
            crate::evidence::fact::ResourceScope::Unknown,
        ) => true,
        _ => false,
    }
}

/// Batch adapter errors keep contradictory evidence distinct from invalid
/// classifier-to-finding or amount bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsBatchProjectionError {
    Allocation,
    TooManyAssessments { actual: usize, max: usize },
    ConflictingEvidence,
    Inventory(InventorySavingsProjectionError),
    InventoryEvidenceRequired,
    Projection(SavingsProjectionError),
}

/// Bind a caller-supplied classification to the original finding and stable
/// evidence context for the savings CSV boundary. `NoDirectCharge` requires
/// `project_inventory_savings`, which derives it from current inventory. The
/// amount string is checked against the classifier result without allocating.
/// ECR claims remain amountless until backed by a production quote.
pub fn project_savings_recommendation<'a>(
    check: CheckId,
    finding: FindingView<'a>,
    classification: &Classification,
    amount: Option<&'a str>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, SavingsProjectionError> {
    if *classification == Classification::Unpriced(UnpricedReason::NoDirectCharge) {
        return Err(SavingsProjectionError::InventoryEvidenceRequired);
    }
    project_savings_recommendation_validated(
        check,
        finding,
        classification,
        amount,
        currency,
        billing_period,
    )
}

fn project_savings_recommendation_validated<'a>(
    check: CheckId,
    finding: FindingView<'a>,
    classification: &Classification,
    amount: Option<&'a str>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, SavingsProjectionError> {
    if !finding_matches_check(check, finding) {
        return Err(SavingsProjectionError::FindingDoesNotMatchCheck);
    }
    if !classification_matches_check(check, classification) {
        return Err(SavingsProjectionError::ClassificationDoesNotMatchCheck);
    }
    if let Classification::Priced { monthly_savings } = classification {
        if finding.next_action() != NextAction::Assess
            || !priced_amount_matches_evidence(finding, *monthly_savings)
        {
            return Err(SavingsProjectionError::PricedEvidenceNotCurrent);
        }
        if currency != "USD" || billing_period != BillingPeriod::Monthly {
            return Err(SavingsProjectionError::PricedUnitsDoNotMatch);
        }
    }
    let expected = match classification {
        Classification::Priced { monthly_savings } => Some(
            format_priced_amount(*monthly_savings)
                .ok_or(SavingsProjectionError::InvalidPricedAmount)?,
        ),
        Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::Unpriced(_)
        | Classification::NotEligible => None,
    };
    if amount != expected.as_deref() {
        return Err(SavingsProjectionError::AmountDoesNotMatchClassification);
    }
    SavingsRecommendationInput::new(finding, amount, currency, billing_period)
        .map_err(SavingsProjectionError::InvalidInput)
}

fn priced_amount_matches_evidence(finding: FindingView<'_>, monthly_savings: i128) -> bool {
    let AmountBasis::Gross { usd_micros } = finding.amount_basis() else {
        return false;
    };
    u64::try_from(monthly_savings)
        .ok()
        .and_then(|dollars| dollars.checked_mul(1_000_000))
        == Some(usd_micros)
}

fn finding_matches_check(check: CheckId, finding: FindingView<'_>) -> bool {
    let metadata = policy(check);
    finding.finding().rule_id() == metadata.rule_id
        && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
        && finding.resource().kind.as_str() == metadata.resource_kind
}

fn classification_matches_check(check: CheckId, classification: &Classification) -> bool {
    match (check, classification) {
        // ECR has no linked dated/scoped quote authority; a scalar fixture
        // cannot be projected as USD savings.
        (CheckId::UnreferencedEcrLayerBytes, Classification::Priced { .. }) => false,
        (
            CheckId::EmptyEcsCapacityProvider,
            Classification::Unpriced(UnpricedReason::NoDirectCharge),
        ) => true,
        (
            CheckId::UnreferencedEcrLayerBytes,
            Classification::Unpriced(
                UnpricedReason::RetentionBlocksCleanup | UnpricedReason::ProtectionBlocksCleanup,
            ),
        ) => true,
        (CheckId::UnreferencedEcrLayerBytes, Classification::BelowThreshold { .. }) => false,
        (
            CheckId::EmptyEcsCapacityProvider,
            Classification::NotAssessed(
                NotAssessedReason::InvalidQuantity
                | NotAssessedReason::MissingTaskCount
                | NotAssessedReason::MissingScope,
            ),
        ) => true,
        (
            CheckId::UnreferencedEcrLayerBytes,
            Classification::NotAssessed(
                NotAssessedReason::InvalidQuantity
                | NotAssessedReason::InvalidRate
                | NotAssessedReason::InvalidConfig
                | NotAssessedReason::MissingStorageRate
                | NotAssessedReason::MissingUnreferencedBytes
                | NotAssessedReason::MissingRetentionStatus
                | NotAssessedReason::MissingProtectionStatus
                | NotAssessedReason::MissingLookback
                | NotAssessedReason::MissingScope
                | NotAssessedReason::ArithmeticOverflow,
            ),
        ) => true,
        // A not-eligible result is a non-match, not a publishable finding.
        _ => false,
    }
}

/// Projection errors are explicit; an absent or mismatched price never reaches
/// the report boundary as a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsProjectionError {
    FindingDoesNotMatchCheck,
    ClassificationDoesNotMatchCheck,
    /// A priced claim requires current known-scope evidence and an exact gross-micros match.
    PricedEvidenceNotCurrent,
    /// Priced amounts are USD monthly values and cannot be relabeled by callers.
    PricedUnitsDoNotMatch,
    InvalidPricedAmount,
    InventoryEvidenceRequired,
    AmountDoesNotMatchClassification,
    InvalidInput(SavingsInputError),
}

/// Formats a positive priced delta as a bounded decimal string (whole dollars).
pub fn format_priced_amount(monthly_savings: i128) -> Option<String> {
    if monthly_savings <= 0 {
        return None;
    }
    Some(monthly_savings.to_string())
}

/// Whether a classification carries a savings claim at all.
pub const fn carries_savings_claim(classification: &Classification) -> bool {
    matches!(classification, Classification::Priced { .. })
}

/// Reason text surfaced in the finding note for an unpriced outcome.
pub const fn unpriced_reason_text(reason: UnpricedReason) -> &'static str {
    match reason {
        UnpricedReason::NoDirectCharge => "no direct charge",
        UnpricedReason::RetentionBlocksCleanup => "retention policy governs layers",
        UnpricedReason::ProtectionBlocksCleanup => "protection covers layers",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecr_external_price_classifications_cannot_cross_projection_boundary() {
        assert!(!classification_matches_check(
            CheckId::UnreferencedEcrLayerBytes,
            &Classification::Priced {
                monthly_savings: 48
            },
        ));
        assert!(!classification_matches_check(
            CheckId::UnreferencedEcrLayerBytes,
            &Classification::BelowThreshold { delta: 0 },
        ));
        assert!(!classification_matches_check(
            CheckId::UnreferencedEcrLayerBytes,
            &Classification::BelowThreshold { delta: 48 },
        ));
    }

    #[test]
    fn priced_amount_formats_positive_delta() {
        assert_eq!(format_priced_amount(48).as_deref(), Some("48"));
    }

    #[test]
    fn priced_amount_none_for_non_positive() {
        assert_eq!(format_priced_amount(0), None);
        assert_eq!(format_priced_amount(-5), None);
    }

    #[test]
    fn savings_claim_only_for_priced() {
        assert!(carries_savings_claim(&Classification::Priced {
            monthly_savings: 48
        }));
        assert!(!carries_savings_claim(&Classification::BelowThreshold {
            delta: 0
        }));
        assert!(!carries_savings_claim(&Classification::Unpriced(
            UnpricedReason::NoDirectCharge
        )));
        assert!(!carries_savings_claim(&Classification::NotEligible));
    }

    #[test]
    fn unpriced_reasons_have_stable_text() {
        assert_eq!(
            unpriced_reason_text(UnpricedReason::NoDirectCharge),
            "no direct charge"
        );
        assert_eq!(
            unpriced_reason_text(UnpricedReason::RetentionBlocksCleanup),
            "retention policy governs layers"
        );
        assert_eq!(
            unpriced_reason_text(UnpricedReason::ProtectionBlocksCleanup),
            "protection covers layers"
        );
    }
}
