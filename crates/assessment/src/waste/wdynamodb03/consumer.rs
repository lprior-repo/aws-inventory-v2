#[cfg(not(inventory_verus))]
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

use super::*;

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
        &self.resource == finding.resource()
            && self.resource.kind.as_str() == DYNAMODB_TABLE_KIND
            && self.resource.id.as_str().as_bytes() == finding.finding().subject_key()
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        self.evidence_reference == finding.finding().selected_provenance().evidence_reference()
            && self.period == finding.finding().period()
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
    pub fn items(&self) -> &[DynamoDbResult] {
        &self.items
    }

    pub fn priced_total_monthly_savings(&self) -> i128 {
        self.priced_total_monthly_savings
    }

    pub fn publication(&self) -> &[DynamoDbResult] {
        &self.publication
    }
}

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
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
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, result.binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

#[cfg(not(inventory_verus))]
fn same_duplicate_key(left: &DynamoDbResult, right: &DynamoDbResult) -> bool {
    left.check == right.check
        && left.binding.resource == right.binding.resource
        && left.binding.source == right.binding.source
        && left.binding.stable_id == right.binding.stable_id
}

#[cfg(not(inventory_verus))]
pub fn classify_batch(
    view: &AssessmentView<'_>,
    inputs: &[DynamoDbInput],
    rates: DynamoDbRates,
) -> Vec<DynamoDbResult> {
    let mut results: Vec<DynamoDbResult> = Vec::new();
    let mut binding_validity: Vec<bool> = Vec::new();
    for input in inputs {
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
        if let Some(index) = results
            .iter()
            .position(|existing| same_duplicate_key(existing, &result))
        {
            let existing_valid = binding_validity[index];
            if binding_valid && !existing_valid {
                results[index] = result;
                binding_validity[index] = true;
            } else if binding_valid
                && existing_valid
                && (results[index].evidence != result.evidence
                    || results[index].binding != result.binding)
            {
                results[index].invalidate(NotAssessedReason::InvalidEvidence);
            }
            continue;
        }
        results.push(result);
        binding_validity.push(binding_valid);
    }
    results
}

#[cfg(not(inventory_verus))]
pub fn assess_dynamodb(view: &AssessmentView<'_>, request: &DynamoDbRequest) -> DynamoDbAssessment {
    let mut items = classify_batch(view, &request.inputs, request.rates);
    let mut priced_total_monthly_savings = 0i128;
    let mut overflow = false;
    for item in &items {
        if let (
            Disposition::Finding(_),
            EconomicEffect::AvoidableSavings {
                usd_micros,
                period_days: 30,
                ..
            },
        ) = (item.disposition, item.economic_effect)
        {
            match priced_total_monthly_savings.checked_add(usd_micros) {
                Some(total) => priced_total_monthly_savings = total,
                None => {
                    overflow = true;
                    break;
                }
            }
        }
    }
    if overflow {
        for item in &mut items {
            if matches!(item.disposition, Disposition::Finding(_)) {
                item.invalidate(NotAssessedReason::ArithmeticOverflow);
            }
        }
        priced_total_monthly_savings = 0;
    }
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
#[derive(Clone, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    pub check: CheckId,
    pub finding: FindingView<'view>,
    pub outcome: SavingsOutcome,
}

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

#[cfg(not(inventory_verus))]
impl<'view> SavingsRecommendation<'view> {
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    pub fn priced_amount_micros(&self) -> Option<i128> {
        match self.outcome {
            SavingsOutcome::Priced { usd_micros, .. } if usd_micros > 0 => Some(usd_micros),
            _ => None,
        }
    }
}

#[cfg(not(inventory_verus))]
pub fn recommendations<'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'data>> {
    assessment
        .items
        .iter()
        .filter_map(|result| {
            let finding = finding_for_result(view, result)?;
            Some(SavingsRecommendation {
                check: result.check,
                finding,
                outcome: outcome_from_result(result),
            })
        })
        .collect()
}

#[cfg(not(inventory_verus))]
pub fn current_recommendations<'data>(
    view: &AssessmentView<'data>,
    assessment: &DynamoDbAssessment,
) -> Vec<SavingsRecommendation<'data>> {
    recommendations(view, assessment)
}

#[cfg(not(inventory_verus))]
fn format_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{fraction:06}")
    }
}

#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation.priced_amount_micros().map(format_amount)
}

#[cfg(not(inventory_verus))]
fn outcome_amount_text(outcome: SavingsOutcome) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        SavingsOutcome::Priced { usd_micros, .. } if usd_micros <= 0 => {
            Err(SavingsInputError::InvalidAmount)
        }
        SavingsOutcome::Priced { usd_micros, .. } => Ok(Some(format_amount(usd_micros))),
        _ => Ok(None),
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
    let bound_section = view.sections().iter().find(|section| {
        section
            .findings()
            .iter()
            .any(|finding| finding == &recommendation.finding)
    });
    let Some(bound_section) = bound_section else {
        return Ok(None);
    };
    if is_historical(view, &recommendation.finding)
        || !source_link_matches(
            bound_section,
            &recommendation.finding,
            recommendation.finding.finding().evidence_source(),
        )
    {
        return Ok(None);
    }
    let mut matching_results = assessment.items().iter().filter(|result| {
        result.check == recommendation.check
            && result_evidence_matches(result, &recommendation.finding)
            && source_link_matches(
                bound_section,
                &recommendation.finding,
                result.binding.source.as_bytes(),
            )
    });
    let result = matching_results
        .next()
        .ok_or(SavingsInputError::InvalidAmount)?;
    if matching_results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_finding =
        finding_for_result(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if recommendation.finding != expected_finding {
        return Err(SavingsInputError::InvalidAmount);
    }
    let actual_outcome = outcome_from_result(result);
    if recommendation.outcome != actual_outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_amount = outcome_amount_text(actual_outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() {
        return Ok(None);
    }
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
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

#[cfg(not(inventory_verus))]
pub fn assess_and_project_savings_csv<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    request: &DynamoDbRequest,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<(DynamoDbAssessment, String), DynamoDbSavingsProjectionError> {
    let assessment = assess_dynamodb(view, request);
    let csv = project_savings_csv(view, safe_report, &assessment, currency, billing_period)?;
    Ok((assessment, csv))
}
