#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnattachedNotebookStorage,
    ExpiredTrainingArtifact,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnattachedNotebookStorage => "wml03.unattached_notebook_storage",
            CheckId::ExpiredTrainingArtifact => "wml03.expired_training_artifact",
        }
    }

    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::UnattachedNotebookStorage => {
                ("sagemaker:DescribeNotebookInstance+CloudWatch", "GiB-month")
            }
            CheckId::ExpiredTrainingArtifact => ("sagemaker:DescribeTrainingJob", "byte-month"),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    NotebookInstance,
    TrainingArtifact,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlEvidence {
    pub resource_kind: ResourceKind,
    pub unattached: bool,
    pub artifact_age_observed: bool,
    pub artifact_age_days: i128,
    pub artifact_active: bool,
    pub quantity: i128,
    pub age_days: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlPolicy {
    pub notebook_threshold: i128,
    pub artifact_threshold: i128,
    pub retention_days: i128,
    pub artifact_retention_days: i128,
}

#[cfg(not(inventory_verus))]
impl MlPolicy {
    pub const fn default_policy() -> Self {
        Self {
            notebook_threshold: 10,
            artifact_threshold: 24,
            retention_days: 30,
            artifact_retention_days: 90,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlRates {
    pub rate_per_unit: Option<i128>,
}

#[cfg(any(test, kani))]
impl MlRates {
    pub const fn resolved(rate_per_unit: i128) -> Self {
        Self {
            rate_per_unit: Some(rate_per_unit),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidAge,
    InvalidRate,
    InvalidObservation,
    InvalidBinding,
    MissingRate,
    MissingObservation,
    InvalidPolicy,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn threshold_classification_spec(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

pub open spec fn priced_gate_spec(
    ev: MlEvidence,
    policy: MlPolicy,
    rates: MlRates,
    threshold: i128,
) -> Classification {
    if ev.age_days < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    } else if ev.quantity < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if policy.retention_days < 0 || threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else {
        match rates.rate_per_unit {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) => {
                if rate < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                } else {
                    let product = ev.quantity as int * rate as int;
                    if product < i128::MIN as int || product > i128::MAX as int {
                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                    } else if ev.age_days < policy.retention_days {
                        Classification::NotEligible
                    } else {
                        threshold_classification_spec(product as i128, threshold)
                    }
                }
            },
        }
    }
}

pub open spec fn classify_notebook_spec(
    ev: MlEvidence,
    policy: MlPolicy,
    rates: MlRates,
) -> Classification {
    match ev.resource_kind {
        ResourceKind::NotebookInstance => {
            if !ev.unattached {
                Classification::NotEligible
            } else {
                priced_gate_spec(ev, policy, rates, policy.notebook_threshold)
            }
        },
        ResourceKind::TrainingArtifact => Classification::NotEligible,
    }
}

pub open spec fn classify_artifact_spec(
    ev: MlEvidence,
    policy: MlPolicy,
    rates: MlRates,
) -> Classification {
    match ev.resource_kind {
        ResourceKind::TrainingArtifact => {
            if !ev.artifact_age_observed {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if ev.artifact_age_days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidObservation)
            } else if policy.artifact_retention_days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if ev.artifact_active || ev.artifact_age_days < policy.artifact_retention_days {
                Classification::NotEligible
            } else {
                priced_gate_spec(ev, policy, rates, policy.artifact_threshold)
            }
        },
        ResourceKind::NotebookInstance => Classification::NotEligible,
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    ev: MlEvidence,
    policy: MlPolicy,
    rates: MlRates,
) -> Classification {
    match check {
        CheckId::UnattachedNotebookStorage => classify_notebook_spec(ev, policy, rates),
        CheckId::ExpiredTrainingArtifact => classify_artifact_spec(ev, policy, rates),
    }
}

}
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
live_consumer::impl_binding_matches!(MlBinding);

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlInput {
    pub binding: MlBinding,
    pub check: CheckId,
    pub evidence: MlEvidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlResult {
    pub binding: MlBinding,
    pub check: CheckId,
    pub evidence: MlEvidence,
    pub classification: Classification,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlRequest {
    pub inputs: Vec<MlInput>,
    pub rates: MlRates,
    pub policy: MlPolicy,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlAssessment {
    items: Vec<MlResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<MlResult>,
}

#[cfg(not(inventory_verus))]
impl MlAssessment {
    pub fn items(&self) -> &[MlResult] {
        &self.items
    }

    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    pub fn publication(&self) -> &[MlResult] {
        &self.publication
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, policy, rates),
))]
pub fn classify(
    check: CheckId,
    ev: MlEvidence,
    policy: MlPolicy,
    rates: MlRates,
) -> Classification {
    let result = match check {
        CheckId::UnattachedNotebookStorage => classify_notebook(ev, policy, rates),
        CheckId::ExpiredTrainingArtifact => classify_artifact(ev, policy, rates),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, ev, policy, rates)) by {
            reveal(classify_spec);
            reveal(classify_notebook_spec);
            reveal(classify_artifact_spec);
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_notebook_spec(ev, policy, rates),
))]
fn classify_notebook(ev: MlEvidence, policy: MlPolicy, rates: MlRates) -> Classification {
    match ev.resource_kind {
        ResourceKind::NotebookInstance => {
            if !ev.unattached {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotEligible == classify_notebook_spec(ev, policy, rates)) by {
                        reveal(classify_notebook_spec);
                    }
                }
                Classification::NotEligible
            } else {
                let result = priced_gate(ev, policy, rates, policy.notebook_threshold);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == classify_notebook_spec(ev, policy, rates)) by {
                        reveal(classify_notebook_spec);
                        reveal(priced_gate_spec);
                    }
                }
                result
            }
        }
        ResourceKind::TrainingArtifact => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotEligible == classify_notebook_spec(ev, policy, rates)) by {
                    reveal(classify_notebook_spec);
                }
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_artifact_spec(ev, policy, rates),
))]
fn classify_artifact(ev: MlEvidence, policy: MlPolicy, rates: MlRates) -> Classification {
    match ev.resource_kind {
        ResourceKind::TrainingArtifact => {
            if !ev.artifact_age_observed {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotAssessed(NotAssessedReason::MissingObservation)
                        == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else if ev.artifact_age_days < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                        == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidObservation)
            } else if policy.artifact_retention_days < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                        == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                    }
                }
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else if ev.artifact_active || ev.artifact_age_days < policy.artifact_retention_days {
                #[cfg(inventory_verus)]
                proof! {
                    assert(Classification::NotEligible == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                    }
                }
                Classification::NotEligible
            } else {
                let result = priced_gate(ev, policy, rates, policy.artifact_threshold);
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == classify_artifact_spec(ev, policy, rates)) by {
                        reveal(classify_artifact_spec);
                        reveal(priced_gate_spec);
                    }
                }
                result
            }
        }
        ResourceKind::NotebookInstance => {
            #[cfg(inventory_verus)]
            proof! {
                assert(Classification::NotEligible == classify_artifact_spec(ev, policy, rates)) by {
                    reveal(classify_artifact_spec);
                }
            }
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_gate_spec(ev, policy, rates, threshold),
))]
fn priced_gate(
    ev: MlEvidence,
    policy: MlPolicy,
    rates: MlRates,
    threshold: i128,
) -> Classification {
    let result = if ev.age_days < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    } else if ev.quantity < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if policy.retention_days < 0 || threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else {
        match rates.rate_per_unit {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) if rate < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(rate) => match ev.quantity.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(monthly_cost) => {
                    if ev.age_days < policy.retention_days {
                        Classification::NotEligible
                    } else {
                        threshold_classification(monthly_cost, threshold)
                    }
                }
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == priced_gate_spec(ev, policy, rates, threshold)) by {
            reveal(priced_gate_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(cost, threshold),
))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    let result = if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == threshold_classification_spec(cost, threshold)) by {
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[MlInput],
    policy: MlPolicy,
    rates: MlRates,
) -> Vec<MlResult> {
    let mut results: Vec<MlResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    for input in inputs {
        let mut result = MlResult {
            binding: input.binding.clone(),
            check: input.check,
            evidence: input.evidence,
            classification: classify(input.check, input.evidence, policy, rates),
        };
        let binding_valid = finding_for_result(view, &result).is_some();
        if !binding_valid
            && matches!(
                result.classification,
                Classification::Priced { .. }
                    | Classification::BelowThreshold { .. }
                    | Classification::NotAssessed(NotAssessedReason::MissingRate)
            )
        {
            result.classification = Classification::NotAssessed(NotAssessedReason::InvalidBinding);
        }
        if let Some((existing, existing_valid)) = results
            .iter_mut()
            .zip(binding_validity.iter_mut())
            .find(|(existing, _)| {
                existing.check == input.check
                    && existing.binding.resource == input.binding.resource
                    && existing.binding.source == input.binding.source
                    && existing.binding.stable_id == input.binding.stable_id
            })
        {
            if binding_valid && !*existing_valid {
                *existing = result;
                *existing_valid = true;
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
    }
    results
}

#[cfg(not(inventory_verus))]
pub fn assess_ml(view: &AssessmentView<'_>, request: &MlRequest) -> MlAssessment {
    let items = classify_batch(view, &request.inputs, request.policy, request.rates);
    let (priced_total_monthly_savings, publication) =
        live_consumer::publish_saturating(&items, |item| match item.classification {
            Classification::Priced { monthly_savings } => Some(monthly_savings),
            _ => None,
        });
    MlAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

#[cfg(not(inventory_verus))]
pub type SavingsOutcome = super::live_consumer::SavingsOutcome<NotAssessedReason>;

#[cfg(not(inventory_verus))]
live_consumer::impl_outcome_from_classification!(Classification, SavingsOutcome);

#[cfg(not(inventory_verus))]
live_consumer::impl_savings_recommendation_accessors!(SavingsRecommendation);

#[cfg(not(inventory_verus))]
impl<'view> SavingsRecommendation<'view> {
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        live_consumer::priced_micros(&self.outcome)
    }
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &MlResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &MlResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
}

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &MlResult,
) -> Option<FindingView<'view>> {
    live_consumer::unique_current_finding(view, result.binding.source.as_bytes(), |_, finding| {
        result_identity_matches(result, finding)
    })
    .filter(|finding| result_evidence_matches(result, finding))
}

#[cfg(not(inventory_verus))]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &MlAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    live_consumer::project_recommendations(
        view,
        &assessment.items,
        |result| !matches!(result.classification, Classification::NotEligible),
        finding_for_result,
        |result, finding| SavingsRecommendation {
            check: result.check,
            finding,
            outcome: outcome_from_classification(result.classification),
        },
    )
}

#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &MlAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    if matches!(
        recommendation.outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if monthly_savings_micros <= 0
    ) {
        return Err(SavingsInputError::InvalidAmount);
    }
    let Some(validated) = live_consumer::validated_savings(
        live_consumer::verified_result(
            view,
            recommendation.finding,
            assessment.items(),
            |result| {
                (result.check == recommendation.check
                    && result_evidence_matches(result, &recommendation.finding))
                .then_some(result.binding.source.as_bytes())
            },
            finding_for_result,
        )?,
        |result| outcome_from_classification(result.classification),
        &recommendation.outcome,
        |outcome: &SavingsOutcome| outcome.amount_text(),
        amount,
        |_| Ok(()),
    )?
    else {
        return Ok(None);
    };
    live_consumer::build_savings_input(validated, currency, billing_period).map(Some)
}

#[cfg(not(inventory_verus))]
pub fn current_recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &MlAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    recommendations(view, assessment)
}

#[cfg(not(inventory_verus))]
use super::live_consumer::{self, format_priced_amount};
#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(test)]
mod tests {
    include!("wml03/tests.rs");
}
