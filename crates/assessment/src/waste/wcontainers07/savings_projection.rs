use super::{CheckId, Classification, NotAssessedReason, policy};

use crate::evidence::view::FindingView;
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use inventory_core::inventory::ResourceKey;
use inventory_core::record::RecordRead;

#[derive(Clone, Copy)]
pub struct InventorySavingsAssessment<'a> {
    pub check: CheckId,
    pub resource: &'a ResourceKey,
    pub record: &'a (dyn RecordRead + 'a),
    pub fields: super::inventory::InventoryFields,
    pub finding: FindingView<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct ProjectedSavingsAssessment<'a> {
    classification: Classification,
    recommendation: SavingsRecommendationInput<'a>,
}

impl<'a> ProjectedSavingsAssessment<'a> {
    #[must_use]
    pub fn classification(&self) -> Classification {
        self.classification
    }

    #[must_use]
    pub fn recommendation(&self) -> SavingsRecommendationInput<'a> {
        self.recommendation
    }
}

pub fn project_inventory_savings<'a>(
    assessment: InventorySavingsAssessment<'a>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<(Classification, SavingsRecommendationInput<'a>), InventorySavingsProjectionError> {
    let (classification, recommendation, _) =
        inventory_projection(&assessment, currency, billing_period)?;
    Ok((classification, recommendation))
}

#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub enum InventorySavingsProjectionError {
    #[error("inventory evidence was invalid")]
    Inventory(#[from] super::inventory::InventoryEvidenceError),
    #[error("finding does not describe the observed inventory resource")]
    ResourceMismatch,
    #[error("savings recommendation projection rejected the policy result")]
    Projection(#[from] SavingsProjectionError),
}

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
        let prior_assessments = match assessments.get(..index) {
            Some(prior_assessments) => prior_assessments,
            None => &[],
        };
        if let Some(prior) = prior_assessments.iter().find(|prior| {
            prior.check == assessment.check
                && same_finding_subject(&prior.finding, &assessment.finding)
        }) {
            reject_conflicting_projection(
                prior,
                &ProjectedInventoryAssessment {
                    assessment,
                    currency,
                    billing_period,
                    classification,
                    recommendation: &recommendation,
                    evidence: &evidence,
                },
            )?;
            continue;
        }
        projected.push(ProjectedSavingsAssessment {
            classification,
            recommendation,
        });
    }
    Ok(projected)
}

struct ProjectedInventoryAssessment<'a, 'b> {
    assessment: &'b InventorySavingsAssessment<'a>,
    currency: &'a str,
    billing_period: BillingPeriod,
    classification: Classification,
    recommendation: &'b SavingsRecommendationInput<'a>,
    evidence: &'b super::SubjectEvidence,
}

fn reject_conflicting_projection<'a>(
    prior: &InventorySavingsAssessment<'a>,
    projected: &ProjectedInventoryAssessment<'a, '_>,
) -> Result<(), SavingsBatchProjectionError> {
    let (prior_classification, prior_recommendation, prior_evidence) =
        inventory_projection(prior, projected.currency, projected.billing_period)?;
    if prior_classification == projected.classification
        && prior_evidence == *projected.evidence
        && prior_recommendation.currency() == projected.recommendation.currency()
        && prior_recommendation.billing_period() == projected.recommendation.billing_period()
        && prior.finding.finding() == projected.assessment.finding.finding()
        && prior.finding.rank() == projected.assessment.finding.rank()
    {
        return Ok(());
    }
    Err(SavingsBatchProjectionError::ConflictingEvidence)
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
    InventorySavingsProjectionError,
> {
    if assessment.resource != assessment.finding.resource() {
        return Err(InventorySavingsProjectionError::ResourceMismatch);
    }
    let evidence = super::inventory::evidence_from_inventory(
        assessment.check,
        assessment.resource,
        assessment.record,
        assessment.fields,
    )?;
    let classification = super::classify(assessment.check, evidence);
    let recommendation = project_savings_recommendation_validated(
        assessment.check,
        &assessment.finding,
        &classification,
        currency,
        billing_period,
    )
    .map_err(InventorySavingsProjectionError::Projection)?;
    Ok((classification, recommendation, evidence))
}

fn same_finding_subject(left: &FindingView<'_>, right: &FindingView<'_>) -> bool {
    let left_finding = left.finding();
    let right_finding = right.finding();
    if left_finding.rule_id() != right_finding.rule_id()
        || left_finding.subject_key() != right_finding.subject_key()
        || left.resource() != right.resource()
    {
        return false;
    }
    match (
        left_finding.selected_context().scope(),
        right_finding.selected_context().scope(),
    ) {
        (
            crate::evidence::fact::ResourceScope::Known(known_left),
            crate::evidence::fact::ResourceScope::Known(known_right),
        ) => known_left == known_right,
        (
            crate::evidence::fact::ResourceScope::Unknown,
            crate::evidence::fact::ResourceScope::Unknown,
        ) => true,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsBatchProjectionError {
    Allocation,
    TooManyAssessments { actual: usize, max: usize },
    ConflictingEvidence,
    Inventory(InventorySavingsProjectionError),
    Projection(SavingsProjectionError),
}

impl From<InventorySavingsProjectionError> for SavingsBatchProjectionError {
    fn from(error: InventorySavingsProjectionError) -> Self {
        match error {
            InventorySavingsProjectionError::Projection(projection_error) => {
                Self::Projection(projection_error)
            }
            InventorySavingsProjectionError::Inventory(_)
            | InventorySavingsProjectionError::ResourceMismatch => Self::Inventory(error),
        }
    }
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsProjectionError {
    #[cfg_attr(
        not(inventory_verus),
        error("finding does not match the Containers check")
    )]
    FindingDoesNotMatchCheck,
    #[cfg_attr(
        not(inventory_verus),
        error("classification does not match the Containers check")
    )]
    ClassificationDoesNotMatchCheck,
    #[cfg_attr(not(inventory_verus), error("savings input is invalid: {0:?}"))]
    InvalidInput(SavingsInputError),
    #[cfg_attr(
        not(inventory_verus),
        error("savings recommendation currency is not USD")
    )]
    UnsupportedCurrency,
    #[cfg_attr(
        not(inventory_verus),
        error("savings recommendation billing period is not Monthly")
    )]
    UnsupportedBillingPeriod,
}

fn project_savings_recommendation_validated<'a>(
    check: CheckId,
    finding: &FindingView<'a>,
    classification: &Classification,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, SavingsProjectionError> {
    if !finding_matches_check(check, finding) {
        return Err(SavingsProjectionError::FindingDoesNotMatchCheck);
    }
    if !classification_matches_check(check, classification) {
        return Err(SavingsProjectionError::ClassificationDoesNotMatchCheck);
    }
    if matches!(
        finding.amount_basis(),
        crate::evidence::fact::AmountBasis::Gross { .. }
            | crate::evidence::fact::AmountBasis::Incremental { .. }
    ) {
        if currency != "USD" {
            return Err(SavingsProjectionError::UnsupportedCurrency);
        }
        if billing_period != BillingPeriod::Monthly {
            return Err(SavingsProjectionError::UnsupportedBillingPeriod);
        }
    }
    SavingsRecommendationInput::new(*finding, None, currency, billing_period)
        .map_err(SavingsProjectionError::InvalidInput)
}

fn finding_matches_check(check: CheckId, finding: &FindingView<'_>) -> bool {
    let metadata = policy(check);
    finding.finding().rule_id() == metadata.rule_id
        && finding.finding().subject_key() == finding.resource().id.as_str().as_bytes()
        && finding.resource().kind.as_str() == metadata.resource_kind
}

fn classification_matches_check(check: CheckId, classification: &Classification) -> bool {
    matches!(
        (check, classification),
        (_, Classification::Finding | Classification::NotEligible)
            | (
                CheckId::EmptyEcsCapacityProvider,
                Classification::NotAssessed(
                    NotAssessedReason::InvalidQuantity
                        | NotAssessedReason::MissingTaskCount
                        | NotAssessedReason::MissingObservationWindow
                        | NotAssessedReason::MissingExclusionStatus
                        | NotAssessedReason::MissingScope
                        | NotAssessedReason::PartialCoverage,
                ),
            )
            | (
                CheckId::UnreferencedEcrLayerBytes,
                Classification::NotAssessed(
                    NotAssessedReason::InvalidQuantity
                        | NotAssessedReason::MissingUnreferencedBytes
                        | NotAssessedReason::MissingManifestReference
                        | NotAssessedReason::MissingScope
                        | NotAssessedReason::PartialCoverage,
                ),
            )
    )
}
