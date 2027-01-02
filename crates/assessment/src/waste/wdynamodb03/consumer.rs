#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use crate::waste::live_consumer::{self, format_priced_amount};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

use super::{
    CheckId, Disposition, DynamoDbEvidence, DynamoDbRates, EconomicEffect, NoEconomicClaimReason,
    NoFindingReason, NotAssessedReason, evaluate,
};

#[cfg(not(inventory_verus))]
const DYNAMODB_TABLE_KIND: &str = "AWS::DynamoDB::Table";

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
impl DynamoDbBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        self.resource.kind.as_str() == DYNAMODB_TABLE_KIND
            && live_consumer::binding_matches_identity(
                &self.resource,
                &self.source,
                &self.stable_id,
                finding,
            )
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        live_consumer::binding_matches_observation(&self.evidence_reference, self.period, finding)
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbInput {
    pub binding: DynamoDbBinding,
    pub check: CheckId,
    pub evidence: DynamoDbEvidence,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbResult {
    pub binding: DynamoDbBinding,
    pub check: CheckId,
    pub evidence: DynamoDbEvidence,
    pub disposition: Disposition,
    pub economic_effect: EconomicEffect,
}

#[cfg(not(inventory_verus))]
impl DynamoDbResult {
    fn invalidate(&mut self, reason: NotAssessedReason) {
        self.disposition = Disposition::NotAssessed(reason);
        self.economic_effect =
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity);
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbRequest {
    pub inputs: Vec<DynamoDbInput>,
    pub rates: DynamoDbRates,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamoDbAssessment {
    items: Vec<DynamoDbResult>,
    priced_total_monthly_savings: i128,
    publication: Vec<DynamoDbResult>,
}

#[cfg(not(inventory_verus))]
impl DynamoDbAssessment {
    read_fields! {
        borrow items: &[DynamoDbResult];
        value priced_total_monthly_savings: i128;
        borrow publication: &[DynamoDbResult];
    }
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &DynamoDbResult, finding: &FindingView<'_>) -> bool {
    finding.finding().rule_id() == result.check.as_str().as_bytes()
        && result.binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &DynamoDbResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding) && result.binding.matches_observation(finding)
}

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &DynamoDbResult,
) -> Option<FindingView<'view>> {
    live_consumer::unique_current_finding(view, result.binding.source.as_bytes(), |_, finding| {
        result_identity_matches(result, finding)
    })
    .filter(|finding| result_evidence_matches(result, finding))
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum BindingState {
    Unbound,
    Accepted,
    Conflicted,
}

#[cfg(not(inventory_verus))]
fn merge_observation(
    existing: &mut DynamoDbResult,
    state: &mut BindingState,
    next: DynamoDbResult,
    incoming: BindingState,
) {
    if incoming == BindingState::Unbound {
        return;
    }
    if *state == BindingState::Unbound {
        *existing = next;
        *state = BindingState::Accepted;
    } else if existing.evidence != next.evidence || existing.binding != next.binding {
        existing.invalidate(NotAssessedReason::InvalidEvidence);
        *state = BindingState::Conflicted;
    }
}

#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[DynamoDbInput],
    rates: DynamoDbRates,
) -> Vec<DynamoDbResult> {
    live_consumer::collect_bindings(
        inputs,
        |input| {
            (
                &input.binding.stable_id,
                input.check.as_str(),
                &input.binding.resource,
                input.binding.source.as_str(),
            )
        },
        |input| {
            let evaluated = evaluate(input.check, input.evidence, rates);
            let mut result = DynamoDbResult {
                binding: input.binding.clone(),
                check: input.check,
                evidence: input.evidence,
                disposition: evaluated.disposition,
                economic_effect: evaluated.economic_effect,
            };
            let binding_valid = finding_for_result(view, &result).is_some();
            if !binding_valid && matches!(result.disposition, Disposition::Finding(_)) {
                result.invalidate(NotAssessedReason::InvalidBinding);
            }
            (
                result,
                if binding_valid {
                    BindingState::Accepted
                } else {
                    BindingState::Unbound
                },
            )
        },
        |state| *state == BindingState::Conflicted,
        merge_observation,
    )
}

#[cfg(not(inventory_verus))]
fn priced_total_monthly_savings(items: &[DynamoDbResult]) -> Option<i128> {
    let mut total = 0_i128;
    for item in items {
        let (
            Disposition::Finding(_),
            EconomicEffect::AvoidableSavings {
                usd_micros,
                period_days: 30,
                ..
            },
        ) = (item.disposition, item.economic_effect)
        else {
            continue;
        };
        total = total.checked_add(usd_micros)?;
    }
    Some(total)
}

#[cfg(not(inventory_verus))]
fn invalidate_finding_items(items: &mut [DynamoDbResult]) {
    for item in items {
        if matches!(item.disposition, Disposition::Finding(_)) {
            item.invalidate(NotAssessedReason::ArithmeticOverflow);
        }
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn assess_dynamodb(view: &AssessmentView<'_>, request: &DynamoDbRequest) -> DynamoDbAssessment {
    let mut items = classify_batch(view, &request.inputs, request.rates);
    let Some(priced_total_monthly_savings) = priced_total_monthly_savings(&items) else {
        invalidate_finding_items(&mut items);
        return DynamoDbAssessment {
            items,
            priced_total_monthly_savings: 0,
            publication: Vec::new(),
        };
    };
    let publication = items
        .iter()
        .filter(|item| {
            matches!(item.disposition, Disposition::Finding(_))
                && matches!(
                    item.economic_effect,
                    EconomicEffect::AvoidableSavings {
                        usd_micros, period_days: 30, ..
                    } if usd_micros > 0
                )
        })
        .cloned()
        .collect();
    DynamoDbAssessment {
        items,
        priced_total_monthly_savings,
        publication,
    }
}

#[cfg(not(inventory_verus))]
crate::waste::live_consumer::savings_recommendation!();

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome {
    Priced { usd_micros: i128, period_days: i128 },
    NotPriced(NotAssessedReason),
    NoFinding(NoFindingReason),
    NoEconomicClaim(NoEconomicClaimReason),
}

#[cfg(not(inventory_verus))]
fn outcome_from_result(result: &DynamoDbResult) -> SavingsOutcome {
    match (result.disposition, result.economic_effect) {
        (
            Disposition::Finding(_),
            EconomicEffect::AvoidableSavings {
                usd_micros,
                period_days,
                ..
            },
        ) if usd_micros > 0 => SavingsOutcome::Priced {
            usd_micros,
            period_days,
        },
        (Disposition::Finding(_), EconomicEffect::NoEconomicClaim(reason)) => {
            SavingsOutcome::NoEconomicClaim(reason)
        }
        (Disposition::NoFinding(reason), _) => SavingsOutcome::NoFinding(reason),
        (Disposition::NotAssessed(reason), _) => SavingsOutcome::NotPriced(reason),
        _ => SavingsOutcome::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
    }
}

live_consumer::impl_savings_recommendation_accessors!(SavingsRecommendation);

impl<'view> SavingsRecommendation<'view> {
    #[must_use]
    pub fn priced_amount_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced { usd_micros, .. } if usd_micros > 0 => Some(usd_micros),
            SavingsOutcome::Priced { .. }
            | SavingsOutcome::NotPriced(_)
            | SavingsOutcome::NoFinding(_)
            | SavingsOutcome::NoEconomicClaim(_) => None,
        }
    }
}

#[cfg(not(inventory_verus))]
pub fn recommendations<'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'data>> {
    live_consumer::project_recommendations(
        view,
        &assessment.items,
        |_| true,
        finding_for_result,
        |result, finding| SavingsRecommendation {
            check: result.check,
            finding,
            outcome: outcome_from_result(result),
        },
    )
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn current_recommendations<'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'data>> {
    recommendations(view, assessment)
}

#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_amount_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
fn outcome_amount_text(outcome: SavingsOutcome) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        SavingsOutcome::Priced { usd_micros, .. } => {
            live_consumer::priced_amount_text(usd_micros).map(Some)
        }
        SavingsOutcome::NotPriced(_)
        | SavingsOutcome::NoFinding(_)
        | SavingsOutcome::NoEconomicClaim(_) => Ok(None),
    }
}

#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    let Some(validated) = live_consumer::validated_savings(
        live_consumer::verified_result(
            view,
            &recommendation.finding,
            assessment.items(),
            |result| {
                (result.check == recommendation.check
                    && result_evidence_matches(result, &recommendation.finding))
                .then_some(result.binding.source.as_bytes())
            },
            finding_for_result,
        )?,
        outcome_from_result,
        &recommendation.outcome,
        |outcome: &SavingsOutcome| outcome_amount_text(*outcome),
        amount,
        |_| Ok(()),
    )?
    else {
        return Ok(None);
    };
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(SavingsInputError::InvalidAmount);
    }
    live_consumer::build_savings_input(validated, currency, billing_period).map(Some)
}

#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum DynamoDbSavingsProjectionError {
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(SavingsOutcome),
    #[error("DynamoDB savings use a 30-day billing period")]
    UnsupportedBillingPeriod,
    #[error(transparent)]
    Input(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] SavingsProjectionError),
}

#[cfg(not(inventory_verus))]
pub fn project_savings_csv<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    assessment: &DynamoDbAssessment,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<String, DynamoDbSavingsProjectionError> {
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency.into());
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(DynamoDbSavingsProjectionError::UnsupportedBillingPeriod);
    }
    let recommendations = current_recommendations(view, assessment);
    if recommendations.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRecommendations {
            actual: recommendations.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        }
        .into());
    }
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(recommendations.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for recommendation in &recommendations {
        amounts.push(priced_amount_text(recommendation));
    }

    let mut inputs = Vec::new();
    inputs
        .try_reserve_exact(recommendations.len())
        .map_err(|_| SavingsProjectionError::Allocation)?;
    for (recommendation, amount) in recommendations.iter().zip(&amounts) {
        let Some(input) = savings_input(
            view,
            assessment,
            recommendation,
            amount.as_deref(),
            currency,
            billing_period,
        )?
        else {
            return Err(DynamoDbSavingsProjectionError::NotPriced(
                recommendation.outcome,
            ));
        };
        inputs.push(input);
    }
    Ok(encode_savings_csv(view, safe_report, &inputs)?)
}
